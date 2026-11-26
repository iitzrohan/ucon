//! Local HTTP + 60 Hz WebSocket multi-controller bridge (`ucon-bridge`).
//!
//! Manages multiple simultaneous controllers (same or different brands/models)
//! via `ucon_core::DeviceManager` with automatic hot-plug detection, per-device
//! selection & routing, and JieLi BR23 firmware flashing.

use axum::{
    Json, Router,
    extract::{
        Path as AxumPath, Query, State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    http::{HeaderValue, Method, Request, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use base64::Engine as _;
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::sync::broadcast;
use tower_http::services::{ServeDir, ServeFile};
#[cfg(target_os = "macos")]
use ucon_core::firmware::uboot::UbootError;
use ucon_core::firmware::{
    cdn::{self, ConnectRelease},
    uboot::{Br23Session, FlashReport, UbootDeviceInfo, is_uboot_present},
    ufw::UfwImage,
};
use ucon_core::lighting::LightProfile;
use ucon_core::profile::{GameProfile, ProfileResetSection};
use ucon_core::protocol::{MacroRecordState, MacroTarget};
use ucon_core::{
    ActiveController, ControllerState, DeviceManager, DiscoveredDevice, FirmwareVersion,
    FullBackup,
};

pub const DEFAULT_BRIDGE_PORT: u16 = 41790;

#[derive(Clone, Debug)]
pub struct BridgeConfig {
    pub host: String,
    pub port: u16,
    pub static_dir: Option<PathBuf>,
    pub auto_connect: bool,
}

impl Default for BridgeConfig {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".into(),
            port: DEFAULT_BRIDGE_PORT,
            static_dir: None,
            auto_connect: true,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct CachedUfwEntry {
    pub path: String,
    pub file_name: String,
    pub info: UfwImage,
}

#[derive(Clone, Debug, Serialize)]
pub struct ConnectedDeviceSummary {
    pub id: String,
    pub connected: bool,
    pub selected: bool,
    pub device: DiscoveredDevice,
    pub firmware: Option<FirmwareVersion>,
    pub active_profile: u8,
    pub battery_level: Option<u8>,
    pub charge_state: Option<u8>,
}

#[derive(Clone, Debug, Serialize)]
pub struct BridgeStatus {
    pub connected: bool,
    pub uboot_present: bool,
    pub busy: bool,
    pub selected_id: Option<String>,
    pub device: Option<DiscoveredDevice>,
    pub firmware: Option<FirmwareVersion>,
    pub active_profile: u8,
    pub state_packets: u64,
    pub last_error: Option<String>,
    pub devices: Vec<ConnectedDeviceSummary>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
#[allow(clippy::large_enum_variant)]
pub enum WsEvent {
    State {
        device_id: String,
        state: Box<ControllerState>,
        packets: u64,
    },
    Devices {
        selected_id: Option<String>,
        devices: Vec<ConnectedDeviceSummary>,
    },
    Connection {
        connected: bool,
        uboot_present: bool,
        selected_id: Option<String>,
        device: Option<DiscoveredDevice>,
        firmware: Option<FirmwareVersion>,
        active_profile: u8,
        devices: Vec<ConnectedDeviceSummary>,
        error: Option<String>,
    },
    ProfileChanged {
        device_id: String,
        profile_num: u8,
    },
    FwLog {
        line: String,
    },
    FwJob {
        busy: bool,
        kind: String,
        ok: Option<bool>,
        message: Option<String>,
        probe: Option<UbootDeviceInfo>,
        report: Option<FlashReport>,
        cached: Option<Vec<CachedUfwEntry>>,
    },
}

#[derive(Clone, Debug)]
struct DeviceMeta {
    firmware: FirmwareVersion,
    active_profile: u8,
}

struct AppState {
    manager: DeviceManager,
    selected_id: Mutex<Option<String>>,
    meta: Mutex<HashMap<String, DeviceMeta>>,
    last_error: Mutex<Option<String>>,
    busy: AtomicBool,
    tx: broadcast::Sender<WsEvent>,
}

impl AppState {
    fn new() -> Arc<Self> {
        let (tx, _) = broadcast::channel(256);
        Arc::new(Self {
            manager: DeviceManager::new(),
            selected_id: Mutex::new(None),
            meta: Mutex::new(HashMap::new()),
            last_error: Mutex::new(None),
            busy: AtomicBool::new(false),
            tx,
        })
    }

    fn emit(&self, ev: WsEvent) {
        let _ = self.tx.send(ev);
    }

    fn log_fw(&self, msg: impl Into<String>) {
        let ts = chrono::Local::now().format("%H:%M:%S");
        self.emit(WsEvent::FwLog {
            line: format!("[{ts}] {}", msg.into()),
        });
    }

    fn populate_meta_for(&self, ctrl: &Arc<dyn ActiveController>) -> DeviceMeta {
        let id = ctrl.id().to_string();
        if let Some(existing) = self.meta.lock().unwrap().get(&id).cloned() {
            return existing;
        }
        let firmware = ctrl.read_firmware_version().unwrap_or(FirmwareVersion {
            controller: ctrl.device_info().bcd_version_string(),
            dongle: String::new(),
        });
        let active_profile = ctrl.read_current_profile().unwrap_or(1).clamp(1, 4);
        let dm = DeviceMeta {
            firmware,
            active_profile,
        };
        self.meta.lock().unwrap().insert(id, dm.clone());
        dm
    }

    fn build_device_summaries(&self) -> Vec<ConnectedDeviceSummary> {
        let selected = self.selected_id.lock().unwrap().clone();
        let meta_map = self.meta.lock().unwrap().clone();
        let mut out = Vec::new();
        let mut seen = HashSet::new();

        for ctrl in self.manager.active_sessions() {
            let mut dev = ctrl.device_info().clone();
            dev.capabilities = Some(ctrl.capabilities());
            let id = dev.id.clone();
            seen.insert(id.clone());
            let dm = meta_map.get(&id);
            let st = ctrl.latest_state();
            out.push(ConnectedDeviceSummary {
                selected: selected.as_deref() == Some(id.as_str()),
                connected: true,
                firmware: dm.map(|m| m.firmware.clone()).or_else(|| {
                    Some(FirmwareVersion {
                        controller: dev.bcd_version_string(),
                        dongle: String::new(),
                    })
                }),
                active_profile: dm.map(|m| m.active_profile).unwrap_or(1),
                battery_level: st.as_ref().map(|s| s.battery_level),
                charge_state: st.as_ref().map(|s| s.charge_state),
                id,
                device: dev,
            });
        }

        for dev in self.manager.discovered_devices() {
            if seen.contains(&dev.id) || dev.is_uboot || dev.is_idle_dongle {
                continue;
            }
            out.push(ConnectedDeviceSummary {
                id: dev.id.clone(),
                connected: false,
                selected: false,
                firmware: Some(FirmwareVersion {
                    controller: dev.bcd_version_string(),
                    dongle: String::new(),
                }),
                active_profile: 1,
                battery_level: None,
                charge_state: None,
                device: dev,
            });
        }

        out
    }

    fn ensure_valid_selection(&self) -> Option<String> {
        let mut sel = self.selected_id.lock().unwrap();
        if let Some(cur) = sel.as_ref()
            && self.manager.get(cur).is_some()
        {
            return Some(cur.clone());
        }
        // Pick best active controller (prefer full-config drivers over live-only)
        let mut sessions = self.manager.active_sessions();
        sessions.sort_by_key(|c| {
            let caps = c.capabilities();
            (!caps.profiles, !caps.rumble, c.id().to_string())
        });
        let next = sessions.first().map(|c| c.id().to_string());
        *sel = next.clone();
        next
    }

    fn snapshot_status(&self) -> BridgeStatus {
        let sel_id = self.ensure_valid_selection();
        let active = sel_id.as_deref().and_then(|id| self.manager.get(id));
        let (connected, device, firmware, active_profile, packets) = match active {
            Some(c) => {
                let mut dev = c.device_info().clone();
                dev.capabilities = Some(c.capabilities());
                let dm = self.meta.lock().unwrap().get(c.id()).cloned();
                let fw = dm.as_ref().map(|m| m.firmware.clone()).unwrap_or(FirmwareVersion {
                    controller: dev.bcd_version_string(),
                    dongle: String::new(),
                });
                let prof = dm.as_ref().map(|m| m.active_profile).unwrap_or(1);
                (true, Some(dev), Some(fw), prof, c.state_packet_count())
            }
            None => (false, None, None, 1, 0),
        };
        BridgeStatus {
            connected,
            uboot_present: !connected && is_uboot_present(),
            busy: self.busy.load(Ordering::Relaxed),
            selected_id: sel_id,
            device,
            firmware,
            active_profile,
            state_packets: packets,
            last_error: self.last_error.lock().unwrap().clone(),
            devices: self.build_device_summaries(),
        }
    }

    fn get_controller(&self, device_id: Option<&str>) -> Result<Arc<dyn ActiveController>, ApiError> {
        let target = match device_id {
            Some(id) if !id.is_empty() => Some(id.to_string()),
            _ => self.ensure_valid_selection(),
        };
        let Some(id) = target else {
            return Err(ApiError::bad_request("controller not connected"));
        };
        self.manager
            .get(&id)
            .ok_or_else(|| ApiError::bad_request("controller not connected"))
    }

    fn emit_connection_snapshot(&self, err: Option<String>) {
        let status = self.snapshot_status();
        self.emit(WsEvent::Connection {
            connected: status.connected,
            uboot_present: status.uboot_present,
            selected_id: status.selected_id,
            device: status.device,
            firmware: status.firmware,
            active_profile: status.active_profile,
            devices: status.devices,
            error: err,
        });
    }

    fn sync_and_select(
        self: &Arc<Self>,
        preferred_id: Option<&str>,
    ) -> Result<ConnectPayload, ApiError> {
        let diff = self.manager.sync().map_err(|e| {
            let msg = e.to_string();
            *self.last_error.lock().unwrap() = Some(msg.clone());
            self.emit_connection_snapshot(Some(msg.clone()));
            ApiError::not_found(msg)
        })?;

        for id in &diff.removed {
            self.meta.lock().unwrap().remove(id);
        }
        for id in &diff.added {
            if let Some(ctrl) = self.manager.get(id) {
                self.populate_meta_for(&ctrl);
            }
        }

        if let Some(pref) = preferred_id {
            if self.manager.get(pref).is_none() {
                let _ = self.manager.open_by_id(pref);
            }
            if let Some(ctrl) = self.manager.get(pref) {
                self.populate_meta_for(&ctrl);
                *self.selected_id.lock().unwrap() = Some(pref.to_string());
            }
        }

        let sel_id = self.ensure_valid_selection();
        let Some(id) = sel_id else {
            let msg = self
                .manager
                .any_last_error()
                .unwrap_or_else(|| "No compatible controller found. Connect via USB, 2.4G dongle, or Bluetooth.".into());
            *self.last_error.lock().unwrap() = Some(msg.clone());
            self.emit_connection_snapshot(Some(msg.clone()));
            return Err(ApiError::not_found(msg));
        };

        let ctrl = self
            .manager
            .get(&id)
            .ok_or_else(|| ApiError::not_found("controller disconnected"))?;
        let dm = self.populate_meta_for(&ctrl);
        let profile = ctrl.read_game_profile(dm.active_profile).unwrap_or_default();
        let light = ctrl.read_light_profile().unwrap_or_default();
        let mut device = ctrl.device_info().clone();
        device.capabilities = Some(ctrl.capabilities());

        *self.last_error.lock().unwrap() = None;
        self.emit_connection_snapshot(None);

        Ok(ConnectPayload {
            selected_id: id,
            device,
            firmware: dm.firmware,
            active_profile: dm.active_profile,
            profile,
            light,
            devices: self.build_device_summaries(),
        })
    }
}

#[derive(Serialize)]
struct ConnectPayload {
    selected_id: String,
    device: DiscoveredDevice,
    firmware: FirmwareVersion,
    active_profile: u8,
    profile: GameProfile,
    light: LightProfile,
    devices: Vec<ConnectedDeviceSummary>,
}

#[derive(Deserialize, Default)]
struct DeviceQuery {
    device: Option<String>,
}

#[derive(Debug)]
struct ApiError {
    status: StatusCode,
    message: String,
}

impl ApiError {
    fn bad_request(m: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message: m.into(),
        }
    }
    fn not_found(m: impl Into<String>) -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            message: m.into(),
        }
    }
    fn conflict(m: impl Into<String>) -> Self {
        Self {
            status: StatusCode::CONFLICT,
            message: m.into(),
        }
    }
    fn internal(m: impl Into<String>) -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            message: m.into(),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(serde_json::json!({ "error": self.message }))).into_response()
    }
}

async fn cors_and_pna_middleware(req: Request<axum::body::Body>, next: Next) -> Response {
    if req.method() == Method::OPTIONS {
        let mut resp = StatusCode::NO_CONTENT.into_response();
        apply_cors_headers(resp.headers_mut());
        return resp;
    }
    let mut resp = next.run(req).await;
    apply_cors_headers(resp.headers_mut());
    resp
}

fn apply_cors_headers(headers: &mut axum::http::HeaderMap) {
    headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, HeaderValue::from_static("*"));
    headers.insert(
        header::ACCESS_CONTROL_ALLOW_METHODS,
        HeaderValue::from_static("GET, POST, PUT, DELETE, OPTIONS"),
    );
    headers.insert(
        header::ACCESS_CONTROL_ALLOW_HEADERS,
        HeaderValue::from_static("Content-Type, Authorization"),
    );
    headers.insert(
        header::HeaderName::from_static("access-control-allow-private-network"),
        HeaderValue::from_static("true"),
    );
}

fn build_router(state: Arc<AppState>, static_dir: Option<PathBuf>) -> Router {
    let api = Router::new()
        .route("/api/health", get(api_health))
        .route("/api/devices", get(api_devices))
        .route("/api/devices/{id}/select", post(api_select_device))
        .route("/api/status", get(api_status))
        .route("/api/connect", post(api_connect))
        .route("/api/disconnect", post(api_disconnect))
        .route("/api/profile/{num}", get(api_get_profile).put(api_put_profile))
        .route("/api/profile/{num}/reset", post(api_reset_profile))
        .route("/api/profile/switch", post(api_switch_profile))
        .route("/api/light", get(api_get_light).put(api_put_light))
        .route("/api/light/reset", post(api_reset_light))
        .route("/api/light/play", post(api_light_play))
        .route("/api/light/frame", post(api_light_frame))
        .route("/api/vibrate", post(api_vibrate))
        .route("/api/test-mode", post(api_test_mode))
        .route("/api/macro-record", post(api_macro_record))
        .route("/api/calibration", post(api_calibration))
        .route("/api/backup", get(api_backup))
        .route("/api/restore", post(api_restore))
        .route("/api/firmware/latest", get(api_fw_latest))
        .route("/api/firmware/cached", get(api_fw_cached))
        .route("/api/firmware/fetch", post(api_fw_fetch))
        .route("/api/firmware/inspect-upload", post(api_fw_inspect_upload))
        .route("/api/firmware/probe-uboot", post(api_fw_probe_uboot))
        .route("/api/firmware/backup-flash", post(api_fw_backup_flash))
        .route("/api/firmware/flash", post(api_fw_flash))
        .route("/ws", get(ws_handler))
        .with_state(state);

    let router = if let Some(dir) = static_dir {
        let index = dir.join("index.html");
        api.fallback_service(ServeDir::new(dir).not_found_service(ServeFile::new(index)))
    } else {
        api
    };

    router.layer(middleware::from_fn(cors_and_pna_middleware))
}

pub async fn serve(config: BridgeConfig) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let (addr, fut) = bind_server(config).await?;
    println!("ucon bridge listening on http://{addr}");
    fut.await
}

pub async fn bind_server(
    config: BridgeConfig,
) -> Result<
    (
        SocketAddr,
        impl std::future::Future<Output = Result<(), Box<dyn std::error::Error + Send + Sync>>>,
    ),
    Box<dyn std::error::Error + Send + Sync>,
> {
    let state = AppState::new();
    spawn_telemetry_pump(Arc::clone(&state));
    spawn_hotplug_watcher(Arc::clone(&state));

    if config.auto_connect {
        let s = Arc::clone(&state);
        tokio::task::spawn_blocking(move || {
            let _ = s.sync_and_select(None);
        });
    }

    let app = build_router(state, config.static_dir);
    let listener = TcpListener::bind(format!("{}:{}", config.host, config.port)).await?;
    let local_addr = listener.local_addr()?;

    let fut = async move {
        axum::serve(listener, app).await?;
        Ok(())
    };
    Ok((local_addr, fut))
}

fn spawn_hotplug_watcher(state: Arc<AppState>) {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_millis(1400));
        tick.tick().await;
        loop {
            tick.tick().await;
            if state.busy.load(Ordering::Relaxed) {
                continue;
            }
            let s = Arc::clone(&state);
            let _ = tokio::task::spawn_blocking(move || {
                let prev_selected = s.selected_id.lock().unwrap().clone();
                if let Ok(diff) = s.manager.sync()
                    && (!diff.added.is_empty() || !diff.removed.is_empty())
                {
                    for id in &diff.removed {
                        s.meta.lock().unwrap().remove(id);
                    }
                    for id in &diff.added {
                        if let Some(ctrl) = s.manager.get(id) {
                            s.populate_meta_for(&ctrl);
                        }
                    }
                    let next_selected = s.ensure_valid_selection();
                    if next_selected != prev_selected {
                        s.emit_connection_snapshot(None);
                    } else {
                        s.emit(WsEvent::Devices {
                            selected_id: next_selected,
                            devices: s.build_device_summaries(),
                        });
                    }
                }
            })
            .await;
        }
    });
}

fn spawn_telemetry_pump(state: Arc<AppState>) {
    tokio::spawn(async move {
        let mut last_packets: HashMap<String, u64> = HashMap::new();
        let mut tick = tokio::time::interval(Duration::from_millis(16));
        loop {
            tick.tick().await;
            let sel_id = state.selected_id.lock().unwrap().clone();
            let Some(id) = sel_id else {
                continue;
            };
            let Some(ctrl) = state.manager.get(&id) else {
                state.ensure_valid_selection();
                state.emit_connection_snapshot(None);
                continue;
            };
            for ch in ctrl.take_profile_changes() {
                if (1..=4).contains(&ch.profile_num)
                    && let Ok(mut m) = state.meta.lock()
                    && let Some(entry) = m.get_mut(&id)
                {
                    entry.active_profile = ch.profile_num;
                }
                state.emit(WsEvent::ProfileChanged {
                    device_id: id.clone(),
                    profile_num: ch.profile_num,
                });
            }
            let pkts = ctrl.state_packet_count();
            let prev = last_packets.get(&id).copied().unwrap_or(0);
            if pkts != prev
                && let Some(st) = ctrl.latest_state()
            {
                last_packets.insert(id.clone(), pkts);
                state.emit(WsEvent::State {
                    device_id: id,
                    state: Box::new(st),
                    packets: pkts,
                });
            }
        }
    });
}

// ---------- HTTP Handlers ----------

async fn api_health(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let drivers = state.manager.supported_controllers();
    Json(serde_json::json!({
        "ok": true,
        "name": "ucon-bridge",
        "version": env!("CARGO_PKG_VERSION"),
        "platform": std::env::consts::OS,
        "capabilities": {
            "hid": true,
            "bluetooth": cfg!(any(target_os = "macos", target_os = "windows", target_os = "linux")),
            "multi_device": true,
            "uboot": true,
            "cdn_fetch": true
        },
        "drivers": drivers
    }))
}

async fn api_devices(State(state): State<Arc<AppState>>) -> Json<Vec<ConnectedDeviceSummary>> {
    Json(state.build_device_summaries())
}

async fn api_select_device(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<ConnectPayload>, ApiError> {
    if state.busy.load(Ordering::Relaxed) {
        return Err(ApiError::conflict("firmware operation in progress"));
    }
    let s = Arc::clone(&state);
    tokio::task::spawn_blocking(move || s.sync_and_select(Some(&id)))
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?
        .map(Json)
}

async fn api_status(State(state): State<Arc<AppState>>) -> Json<BridgeStatus> {
    Json(state.snapshot_status())
}

#[derive(Deserialize, Default)]
struct ConnectReq {
    device_id: Option<String>,
}

async fn api_connect(
    State(state): State<Arc<AppState>>,
    body: Option<Json<ConnectReq>>,
) -> Result<Json<ConnectPayload>, ApiError> {
    if state.busy.load(Ordering::Relaxed) {
        return Err(ApiError::conflict("firmware operation in progress"));
    }
    let preferred = body.and_then(|b| b.0.device_id);
    let s = Arc::clone(&state);
    tokio::task::spawn_blocking(move || s.sync_and_select(preferred.as_deref()))
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?
        .map(Json)
}

async fn api_disconnect(
    State(state): State<Arc<AppState>>,
    Query(q): Query<DeviceQuery>,
) -> Json<serde_json::Value> {
    if let Some(id) = q.device {
        state.manager.close(&id);
        state.meta.lock().unwrap().remove(&id);
    } else {
        state.manager.close_all();
        state.meta.lock().unwrap().clear();
        *state.selected_id.lock().unwrap() = None;
    }
    state.emit_connection_snapshot(None);
    Json(serde_json::json!({ "ok": true }))
}

async fn api_get_profile(
    State(state): State<Arc<AppState>>,
    AxumPath(num): AxumPath<u8>,
    Query(q): Query<DeviceQuery>,
) -> Result<Json<GameProfile>, ApiError> {
    let pad = state.get_controller(q.device.as_deref())?;
    tokio::task::spawn_blocking(move || pad.read_game_profile(num))
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?
        .map(Json)
        .map_err(|e| ApiError::bad_request(e.to_string()))
}

async fn api_put_profile(
    State(state): State<Arc<AppState>>,
    AxumPath(num): AxumPath<u8>,
    Query(q): Query<DeviceQuery>,
    Json(profile): Json<GameProfile>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let pad = state.get_controller(q.device.as_deref())?;
    let id = pad.id().to_string();
    let changed = tokio::task::spawn_blocking(move || pad.write_game_profile(num, &profile))
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?
        .map_err(|e| ApiError::bad_request(e.to_string()))?;
    if (1..=4).contains(&num)
        && let Ok(mut m) = state.meta.lock()
        && let Some(entry) = m.get_mut(&id)
    {
        entry.active_profile = num;
    }
    Ok(Json(serde_json::json!({ "ok": true, "changed": changed })))
}

#[derive(Deserialize, Default)]
struct ResetProfileReq {
    #[serde(default)]
    section: ProfileResetSection,
}

async fn api_reset_profile(
    State(state): State<Arc<AppState>>,
    AxumPath(num): AxumPath<u8>,
    Query(q): Query<DeviceQuery>,
    body: Option<Json<ResetProfileReq>>,
) -> Result<Json<GameProfile>, ApiError> {
    let pad = state.get_controller(q.device.as_deref())?;
    let id = pad.id().to_string();
    let section = body.map(|b| b.0.section).unwrap_or_default();
    let prof = tokio::task::spawn_blocking(move || pad.reset_game_profile(num, section))
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?
        .map_err(|e| ApiError::bad_request(e.to_string()))?;
    if (1..=4).contains(&num)
        && let Ok(mut m) = state.meta.lock()
        && let Some(entry) = m.get_mut(&id)
    {
        entry.active_profile = num;
    }
    Ok(Json(prof))
}

#[derive(Deserialize)]
struct SwitchProfileReq {
    profile: u8,
}

async fn api_switch_profile(
    State(state): State<Arc<AppState>>,
    Query(q): Query<DeviceQuery>,
    Json(req): Json<SwitchProfileReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let pad = state.get_controller(q.device.as_deref())?;
    let id = pad.id().to_string();
    let num = req.profile;
    let prof = tokio::task::spawn_blocking(move || -> Result<GameProfile, String> {
        if (1..=4).contains(&num) {
            pad.switch_profile(num).map_err(|e| e.to_string())?;
        }
        pad.read_game_profile(num).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| ApiError::internal(e.to_string()))?
    .map_err(ApiError::bad_request)?;

    if (1..=4).contains(&num)
        && let Ok(mut m) = state.meta.lock()
        && let Some(entry) = m.get_mut(&id)
    {
        entry.active_profile = num;
    }
    Ok(Json(serde_json::json!({
        "active_profile": num,
        "profile": prof
    })))
}

async fn api_get_light(
    State(state): State<Arc<AppState>>,
    Query(q): Query<DeviceQuery>,
) -> Result<Json<LightProfile>, ApiError> {
    let pad = state.get_controller(q.device.as_deref())?;
    tokio::task::spawn_blocking(move || pad.read_light_profile())
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?
        .map(Json)
        .map_err(|e| ApiError::internal(e.to_string()))
}

#[derive(Deserialize)]
struct PutLightReq {
    profile: LightProfile,
    #[serde(default = "default_true")]
    play: bool,
}

fn default_true() -> bool {
    true
}

async fn api_put_light(
    State(state): State<Arc<AppState>>,
    Query(q): Query<DeviceQuery>,
    Json(req): Json<PutLightReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let pad = state.get_controller(q.device.as_deref())?;
    let changed = tokio::task::spawn_blocking(move || -> Result<bool, String> {
        let ch = pad.write_light_profile(&req.profile).map_err(|e| e.to_string())?;
        // Only send `play_lights` automatically for onboard multi-frame controllers (Cyclone 2);
        // DS4 / DualSense live lightbars apply their color immediately on write.
        if req.play && pad.capabilities().profiles {
            let _ = pad.play_lights();
        }
        Ok(ch)
    })
    .await
    .map_err(|e| ApiError::internal(e.to_string()))?
    .map_err(ApiError::bad_request)?;
    Ok(Json(serde_json::json!({ "ok": true, "changed": changed })))
}

async fn api_reset_light(
    State(state): State<Arc<AppState>>,
    Query(q): Query<DeviceQuery>,
) -> Result<Json<LightProfile>, ApiError> {
    let pad = state.get_controller(q.device.as_deref())?;
    tokio::task::spawn_blocking(move || pad.reset_light_profile())
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?
        .map(Json)
        .map_err(|e| ApiError::bad_request(e.to_string()))
}

async fn api_light_play(
    State(state): State<Arc<AppState>>,
    Query(q): Query<DeviceQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let pad = state.get_controller(q.device.as_deref())?;
    tokio::task::spawn_blocking(move || pad.play_lights())
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?
        .map_err(|e| ApiError::bad_request(e.to_string()))?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

#[derive(Deserialize)]
struct LightFrameReq {
    frame: u8,
}

async fn api_light_frame(
    State(state): State<Arc<AppState>>,
    Query(q): Query<DeviceQuery>,
    Json(req): Json<LightFrameReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let pad = state.get_controller(q.device.as_deref())?;
    tokio::task::spawn_blocking(move || pad.show_light_frame(req.frame))
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?
        .map_err(|e| ApiError::bad_request(e.to_string()))?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

#[derive(Deserialize)]
struct VibrateReq {
    left: u8,
    right: u8,
    #[serde(default = "default_400")]
    duration_ms: u64,
}

fn default_400() -> u64 {
    400
}

async fn api_vibrate(
    State(state): State<Arc<AppState>>,
    Query(q): Query<DeviceQuery>,
    Json(req): Json<VibrateReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let pad = state.get_controller(q.device.as_deref())?;
    tokio::task::spawn_blocking(move || {
        if req.duration_ms == 0 {
            pad.vibrate(req.left, req.right)
        } else {
            pad.vibrate_pulse(req.left, req.right, req.duration_ms)
        }
    })
    .await
    .map_err(|e| ApiError::internal(e.to_string()))?
    .map_err(|e| ApiError::bad_request(e.to_string()))?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

#[derive(Deserialize)]
struct TestModeReq {
    enabled: bool,
}

async fn api_test_mode(
    State(state): State<Arc<AppState>>,
    Query(q): Query<DeviceQuery>,
    Json(req): Json<TestModeReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let pad = state.get_controller(q.device.as_deref())?;
    tokio::task::spawn_blocking(move || pad.set_test_mode(req.enabled))
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?
        .map_err(|e| ApiError::bad_request(e.to_string()))?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

#[derive(Deserialize)]
struct MacroRecordReq {
    target: String,
    state: String,
}

async fn api_macro_record(
    State(state): State<Arc<AppState>>,
    Query(q): Query<DeviceQuery>,
    Json(req): Json<MacroRecordReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let pad = state.get_controller(q.device.as_deref())?;
    let target = match req.target.to_ascii_lowercase().as_str() {
        "l4" => MacroTarget::L4,
        "r4" => MacroTarget::R4,
        _ => return Err(ApiError::bad_request("target must be l4 or r4")),
    };
    let rec = match req.state.to_ascii_lowercase().as_str() {
        "start" => MacroRecordState::Start,
        "stop" => MacroRecordState::Stop,
        "cancel" => MacroRecordState::Cancel,
        _ => return Err(ApiError::bad_request("state must be start, stop, or cancel")),
    };
    tokio::task::spawn_blocking(move || pad.set_macro_recording(target, rec))
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?
        .map_err(|e| ApiError::bad_request(e.to_string()))?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

#[derive(Deserialize)]
struct CalibrationReq {
    state: u8,
}

async fn api_calibration(
    State(state): State<Arc<AppState>>,
    Query(q): Query<DeviceQuery>,
    Json(req): Json<CalibrationReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let pad = state.get_controller(q.device.as_deref())?;
    tokio::task::spawn_blocking(move || pad.set_calibration_state(req.state))
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?
        .map_err(|e| ApiError::bad_request(e.to_string()))?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

async fn api_backup(
    State(state): State<Arc<AppState>>,
    Query(q): Query<DeviceQuery>,
) -> Result<Json<FullBackup>, ApiError> {
    let pad = state.get_controller(q.device.as_deref())?;
    tokio::task::spawn_blocking(move || pad.export_backup())
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?
        .map(Json)
        .map_err(|e| ApiError::bad_request(e.to_string()))
}

async fn api_restore(
    State(state): State<Arc<AppState>>,
    Query(q): Query<DeviceQuery>,
    Json(backup): Json<FullBackup>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let pad = state.get_controller(q.device.as_deref())?;
    tokio::task::spawn_blocking(move || pad.restore_backup(&backup))
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?
        .map_err(|e| ApiError::bad_request(e.to_string()))?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

// ---------- Firmware Endpoints ----------

async fn api_fw_latest() -> Result<Json<ConnectRelease>, ApiError> {
    tokio::task::spawn_blocking(cdn::fetch_latest_release)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?
        .map(Json)
        .map_err(|e| ApiError::internal(e.to_string()))
}

fn scan_cached_ufws() -> Vec<CachedUfwEntry> {
    let mut dirs = vec![cdn::default_firmware_dir()];
    dirs.extend(cdn::legacy_firmware_dirs());

    let mut seen_names = HashSet::new();
    let mut out = Vec::new();
    for dir in dirs {
        if let Ok(rd) = fs::read_dir(&dir) {
            for entry in rd.flatten() {
                let p = entry.path();
                if p.extension().is_some_and(|e| e == "ufw")
                    && let Ok(info) = UfwImage::load_file(&p)
                    && seen_names.insert(info.file_name.clone())
                {
                    let file_name = info.file_name.clone();
                    out.push(CachedUfwEntry {
                        path: p.display().to_string(),
                        file_name,
                        info,
                    });
                }
            }
        }
    }
    out.sort_by(|a, b| a.file_name.cmp(&b.file_name));
    out
}

async fn api_fw_cached() -> Json<Vec<CachedUfwEntry>> {
    let list = tokio::task::spawn_blocking(scan_cached_ufws)
        .await
        .unwrap_or_default();
    Json(list)
}

async fn api_fw_fetch(State(state): State<Arc<AppState>>) -> Result<Json<serde_json::Value>, ApiError> {
    if state.busy.swap(true, Ordering::SeqCst) {
        return Err(ApiError::conflict("another firmware job is running"));
    }
    let s = Arc::clone(&state);
    tokio::task::spawn_blocking(move || {
        s.emit(WsEvent::FwJob {
            busy: true,
            kind: "fetch".into(),
            ok: None,
            message: Some("Checking official GameSir CDN...".into()),
            probe: None,
            report: None,
            cached: None,
        });
        let res = (|| -> Result<Vec<CachedUfwEntry>, String> {
            let rel = cdn::fetch_latest_release().map_err(|e| e.to_string())?;
            s.log_fw(format!(
                "Found GameSir Connect v{} ({:.1} MB)",
                rel.version,
                rel.size as f64 / (1024.0 * 1024.0)
            ));
            let dest = cdn::default_firmware_dir();
            cdn::download_and_extract_cyclone2_ufws(&rel, &dest, |m| s.log_fw(m))
                .map_err(|e| e.to_string())?;
            Ok(scan_cached_ufws())
        })();
        s.busy.store(false, Ordering::SeqCst);
        match res {
            Ok(cached) => s.emit(WsEvent::FwJob {
                busy: false,
                kind: "fetch".into(),
                ok: Some(true),
                message: Some(format!("Extracted {} firmware package(s).", cached.len())),
                probe: None,
                report: None,
                cached: Some(cached),
            }),
            Err(e) => {
                s.log_fw(format!("Fetch error: {e}"));
                s.emit(WsEvent::FwJob {
                    busy: false,
                    kind: "fetch".into(),
                    ok: Some(false),
                    message: Some(e),
                    probe: None,
                    report: None,
                    cached: None,
                });
            }
        }
    });
    Ok(Json(serde_json::json!({ "started": true })))
}

#[derive(Deserialize)]
struct InspectUploadReq {
    file_name: String,
    data_base64: String,
    #[serde(default)]
    save_to_cache: bool,
}

async fn api_fw_inspect_upload(
    Json(req): Json<InspectUploadReq>,
) -> Result<Json<CachedUfwEntry>, ApiError> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(&req.data_base64)
        .map_err(|e| ApiError::bad_request(format!("invalid base64: {e}")))?;
    let safe_name = std::path::Path::new(&req.file_name)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "uploaded.ufw".into());
    let info = UfwImage::parse(safe_name.clone(), bytes.clone())
        .map_err(|e| ApiError::bad_request(e.to_string()))?;

    let mut saved_path = String::new();
    if req.save_to_cache {
        let dir = cdn::default_firmware_dir();
        fs::create_dir_all(&dir).map_err(|e| ApiError::internal(e.to_string()))?;
        let target = dir.join(&safe_name);
        fs::write(&target, &bytes).map_err(|e| ApiError::internal(e.to_string()))?;
        saved_path = target.display().to_string();
    }
    Ok(Json(CachedUfwEntry {
        path: saved_path,
        file_name: safe_name,
        info,
    }))
}

#[cfg(target_os = "macos")]
fn locate_sibling_cli() -> Option<PathBuf> {
    if let Ok(exe) = std::env::current_exe() {
        if exe.file_name().is_some_and(|n| n == "ucon") {
            return Some(exe);
        }
        if let Some(dir) = exe.parent() {
            let sibling = dir.join("ucon");
            if sibling.exists() {
                return Some(sibling);
            }
        }
    }
    [
        PathBuf::from("target/release/ucon"),
        PathBuf::from("target/debug/ucon"),
    ]
    .into_iter()
    .find(|candidate| candidate.exists())
}

#[cfg(target_os = "macos")]
fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

#[cfg(target_os = "macos")]
fn run_macos_admin_cli(args: &[String]) -> Result<String, String> {
    let cli = locate_sibling_cli()
        .ok_or_else(|| "could not locate bundled ucon CLI helper binary".to_string())?;
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
    let mut parts = vec![format!("HOME={}", sh_quote(&home)), sh_quote(&cli.to_string_lossy())];
    for a in args {
        parts.push(sh_quote(a));
    }
    let shell_cmd = parts.join(" ");
    let as_escaped = shell_cmd.replace('\\', "\\\\").replace('"', "\\\"");
    let script = format!("do shell script \"{as_escaped}\" with administrator privileges");
    let out = std::process::Command::new("/usr/bin/osascript")
        .args(["-e", &script])
        .output()
        .map_err(|e| format!("failed to launch osascript: {e}"))?;
    if !out.status.success() {
        let raw = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let cleaned = raw
            .split_once("execution error:")
            .map(|(_, rest)| rest.trim())
            .unwrap_or(&raw)
            .trim_end_matches(" (1)")
            .trim()
            .to_string();
        return Err(if cleaned.is_empty() {
            "Administrator authorization cancelled or failed".into()
        } else {
            cleaned
        });
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn open_br23_in_process(state: &Arc<AppState>) -> Result<Br23Session, String> {
    match Br23Session::open_and_init(Duration::from_secs(12), |m| state.log_fw(m)) {
        Ok(sess) => Ok(sess),
        #[cfg(target_os = "macos")]
        Err(UbootError::PermissionDenied(_)) => {
            state.log_fw("macOS Mass Storage holds BR23 UBOOT (4c4a:2342) — requesting administrator permission to detach driver...");
            run_macos_admin_cli(&["fw".into(), "detach-storage".into()])?;
            state.log_fw("macOS Mass Storage detached — opening BR23 UBOOT in-process...");
            Br23Session::open_and_init(Duration::from_secs(6), |m| state.log_fw(m))
                .map_err(|e| e.to_string())
        }
        Err(e) => Err(e.to_string()),
    }
}

fn take_selected_for_uboot(state: &AppState, device_id: Option<&str>) -> Option<Arc<dyn ActiveController>> {
    let target = device_id
        .map(|s| s.to_string())
        .or_else(|| state.selected_id.lock().unwrap().clone());
    target.and_then(|id| state.manager.take(&id))
}

#[derive(Deserialize)]
struct UbootReq {
    #[serde(default)]
    already_in_uboot: bool,
}

async fn api_fw_probe_uboot(
    State(state): State<Arc<AppState>>,
    Query(q): Query<DeviceQuery>,
    Json(req): Json<UbootReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    if state.busy.swap(true, Ordering::SeqCst) {
        return Err(ApiError::conflict("another firmware job is running"));
    }
    let pad_opt = if req.already_in_uboot {
        None
    } else {
        take_selected_for_uboot(&state, q.device.as_deref())
    };
    let s = Arc::clone(&state);
    tokio::task::spawn_blocking(move || {
        s.emit(WsEvent::FwJob {
            busy: true,
            kind: "probe".into(),
            ok: None,
            message: Some("Probing BR23 bootloader (read-only)...".into()),
            probe: None,
            report: None,
            cached: None,
        });
        let res = (|| -> Result<UbootDeviceInfo, String> {
            if let Some(pad) = pad_opt {
                s.log_fw("Rebooting controller into BR23 bootloader...");
                pad.reboot_into_uboot().map_err(|e| e.to_string())?;
                drop(pad);
                std::thread::sleep(Duration::from_millis(700));
            }
            let mut sess = open_br23_in_process(&s)?;
            let info = sess.info.clone();
            s.log_fw(format!(
                "Probe OK: PID='{}' ver='{}' chipkey=0x{:04X} flash={}KB",
                info.flash_product_id,
                info.flash_version_str,
                info.chip_key,
                info.flash_size_bytes / 1024
            ));
            s.log_fw("Rebooting controller back into normal mode...");
            let _ = sess.run_app_reboot();
            Ok(info)
        })();
        s.busy.store(false, Ordering::SeqCst);
        let ok = res.is_ok();
        match res {
            Ok(info) => s.emit(WsEvent::FwJob {
                busy: false,
                kind: "probe".into(),
                ok: Some(true),
                message: Some(format!(
                    "Live flash: {} v{} (chipkey 0x{:04X})",
                    info.flash_product_id, info.flash_version_str, info.chip_key
                )),
                probe: Some(info),
                report: None,
                cached: None,
            }),
            Err(e) => {
                s.log_fw(format!("Probe error: {e}"));
                s.emit(WsEvent::FwJob {
                    busy: false,
                    kind: "probe".into(),
                    ok: Some(false),
                    message: Some(e),
                    probe: None,
                    report: None,
                    cached: None,
                });
            }
        }
        if ok {
            std::thread::sleep(Duration::from_millis(1600));
            let _ = s.sync_and_select(None);
        } else {
            s.emit_connection_snapshot(None);
        }
    });
    Ok(Json(serde_json::json!({ "started": true })))
}

async fn api_fw_backup_flash(
    State(state): State<Arc<AppState>>,
    Query(q): Query<DeviceQuery>,
    Json(req): Json<UbootReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    if state.busy.swap(true, Ordering::SeqCst) {
        return Err(ApiError::conflict("another firmware job is running"));
    }
    let pad_opt = if req.already_in_uboot {
        None
    } else {
        take_selected_for_uboot(&state, q.device.as_deref())
    };
    let s = Arc::clone(&state);
    tokio::task::spawn_blocking(move || {
        s.emit(WsEvent::FwJob {
            busy: true,
            kind: "backup_flash".into(),
            ok: None,
            message: Some("Backing up full 1 MB SPI NOR flash...".into()),
            probe: None,
            report: None,
            cached: None,
        });
        let res = (|| -> Result<(PathBuf, UbootDeviceInfo), String> {
            if let Some(pad) = pad_opt {
                s.log_fw("Rebooting controller into BR23 bootloader...");
                pad.reboot_into_uboot().map_err(|e| e.to_string())?;
                drop(pad);
                std::thread::sleep(Duration::from_millis(700));
            }
            let ts = chrono::Utc::now().format("%Y%m%d_%H%M%S");
            let mut sess = open_br23_in_process(&s)?;
            let info = sess.info.clone();
            let dest = cdn::default_backup_dir().join(format!(
                "{}_{}_backup_{ts}.bin",
                info.flash_product_id,
                info.flash_version_str.replace('.', "_")
            ));
            let path = sess
                .backup_full_flash(&dest, |done, total| {
                    if done.is_multiple_of(128 * 1024) || done == total {
                        s.log_fw(format!("Backup progress: {} / {} KB", done / 1024, total / 1024));
                    }
                })
                .map_err(|e| e.to_string())?;
            s.log_fw("Rebooting controller back into normal mode...");
            let _ = sess.run_app_reboot();
            Ok((path, info))
        })();
        s.busy.store(false, Ordering::SeqCst);
        let ok = res.is_ok();
        match res {
            Ok((path, info)) => {
                let msg = format!("Saved 1 MB SPI flash dump to {}", path.display());
                s.log_fw(&msg);
                s.emit(WsEvent::FwJob {
                    busy: false,
                    kind: "backup_flash".into(),
                    ok: Some(true),
                    message: Some(msg),
                    probe: Some(info),
                    report: None,
                    cached: None,
                });
            }
            Err(e) => {
                s.log_fw(format!("Flash backup error: {e}"));
                s.emit(WsEvent::FwJob {
                    busy: false,
                    kind: "backup_flash".into(),
                    ok: Some(false),
                    message: Some(e),
                    probe: None,
                    report: None,
                    cached: None,
                });
            }
        }
        if ok {
            std::thread::sleep(Duration::from_millis(1600));
            let _ = s.sync_and_select(None);
        } else {
            s.emit_connection_snapshot(None);
        }
    });
    Ok(Json(serde_json::json!({ "started": true })))
}

#[derive(Deserialize)]
struct FlashReq {
    path: String,
    #[serde(default = "default_true")]
    dry_run: bool,
    #[serde(default)]
    already_in_uboot: bool,
}

async fn api_fw_flash(
    State(state): State<Arc<AppState>>,
    Query(q): Query<DeviceQuery>,
    Json(req): Json<FlashReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let img = UfwImage::load_file(std::path::Path::new(&req.path))
        .map_err(|e| ApiError::bad_request(e.to_string()))?;
    if !img.is_valid() {
        return Err(ApiError::bad_request("UFW image failed CRC verification"));
    }
    if state.busy.swap(true, Ordering::SeqCst) {
        return Err(ApiError::conflict("another firmware job is running"));
    }
    let pad_opt = if req.already_in_uboot {
        None
    } else {
        take_selected_for_uboot(&state, q.device.as_deref())
    };
    let s = Arc::clone(&state);
    let kind = if req.dry_run { "dry_run" } else { "flash" }.to_string();
    tokio::task::spawn_blocking(move || {
        s.emit(WsEvent::FwJob {
            busy: true,
            kind: kind.clone(),
            ok: None,
            message: Some(if req.dry_run {
                format!("Running safe dry-run verification for {}...", img.file_name)
            } else {
                format!("Installing {}...", img.file_name)
            }),
            probe: None,
            report: None,
            cached: None,
        });
        let res = (|| -> Result<FlashReport, String> {
            if let Some(pad) = pad_opt {
                s.log_fw("Rebooting controller into BR23 bootloader...");
                pad.reboot_into_uboot().map_err(|e| e.to_string())?;
                drop(pad);
                std::thread::sleep(Duration::from_millis(700));
            }
            let mut sess = open_br23_in_process(&s)?;
            let backup_dir = cdn::default_backup_dir();
            let report = sess
                .flash_ufw(&img, &backup_dir, req.dry_run, |m| s.log_fw(m))
                .map_err(|e| e.to_string())?;
            if req.dry_run {
                let _ = sess.run_app_reboot();
            }
            Ok(report)
        })();
        s.busy.store(false, Ordering::SeqCst);
        let ok = res.is_ok();
        match res {
            Ok(report) => {
                let msg = if report.dry_run {
                    format!(
                        "Dry-run PASSED: {} v{} matches live hardware (chipkey 0x{:04X})",
                        report.image_pid, report.image_version, report.device.chip_key
                    )
                } else {
                    format!(
                        "Flashed {} v{} cleanly (CRC 0x{:04X})",
                        report.image_pid,
                        report.image_version,
                        report.verified_crc16.unwrap_or(0)
                    )
                };
                s.log_fw(&msg);
                s.emit(WsEvent::FwJob {
                    busy: false,
                    kind,
                    ok: Some(true),
                    message: Some(msg),
                    probe: Some(report.device.clone()),
                    report: Some(report),
                    cached: None,
                });
            }
            Err(e) => {
                s.log_fw(format!("Flash error: {e}"));
                s.emit(WsEvent::FwJob {
                    busy: false,
                    kind,
                    ok: Some(false),
                    message: Some(e),
                    probe: None,
                    report: None,
                    cached: None,
                });
            }
        }
        if ok {
            std::thread::sleep(Duration::from_millis(1800));
            let _ = s.sync_and_select(None);
        } else {
            s.emit_connection_snapshot(None);
        }
    });
    Ok(Json(serde_json::json!({ "started": true })))
}

// ---------- WebSocket Stream ----------

async fn ws_handler(ws: WebSocketUpgrade, State(state): State<Arc<AppState>>) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_ws(socket, state))
}

async fn handle_ws(socket: WebSocket, state: Arc<AppState>) {
    let (mut sender, mut receiver) = socket.split();
    let mut rx = state.tx.subscribe();

    let status = state.snapshot_status();
    let init = WsEvent::Connection {
        connected: status.connected,
        uboot_present: status.uboot_present,
        selected_id: status.selected_id,
        device: status.device,
        firmware: status.firmware,
        active_profile: status.active_profile,
        devices: status.devices,
        error: status.last_error,
    };
    if let Ok(txt) = serde_json::to_string(&init) {
        let _ = sender.send(Message::Text(txt.into())).await;
    }

    let send_task = tokio::spawn(async move {
        while let Ok(ev) = rx.recv().await {
            if let Ok(txt) = serde_json::to_string(&ev)
                && sender.send(Message::Text(txt.into())).await.is_err()
            {
                break;
            }
        }
    });

    while let Some(Ok(msg)) = receiver.next().await {
        if matches!(msg, Message::Close(_)) {
            break;
        }
    }
    send_task.abort();
}
