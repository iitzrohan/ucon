//! Native desktop WebView shell (`ucon.app` on macOS, `ucon.exe` on Windows, `ucon` on Linux)
//! powered by `tao` + `wry` and the in-process `ucon-bridge` multi-controller daemon.

use std::path::PathBuf;
use std::sync::mpsc;
use std::thread;
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoop},
    window::WindowBuilder,
};
use ucon_bridge::{BridgeConfig, bind_server};
use wry::WebViewBuilder;

fn locate_web_dist() -> PathBuf {
    if let Ok(exe) = std::env::current_exe()
        && let Some(bin_dir) = exe.parent()
    {
        // macOS `.app`: Contents/MacOS/ucon-desktop -> Contents/Resources/web
        let macos_bundled = bin_dir.join("../Resources/web");
        if macos_bundled.join("index.html").exists() {
            return macos_bundled;
        }
        // Windows / Linux portable layout: <dir>/web/index.html
        let sibling_web = bin_dir.join("web");
        if sibling_web.join("index.html").exists() {
            return sibling_web;
        }
    }
    for candidate in [
        PathBuf::from("web/dist"),
        PathBuf::from("../web/dist"),
        PathBuf::from("../../web/dist"),
    ] {
        if candidate.join("index.html").exists() {
            return candidate;
        }
    }
    PathBuf::from("web/dist")
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let web_dir = locate_web_dist();
    let (tx, rx) = mpsc::channel::<Result<u16, String>>();

    thread::Builder::new()
        .name("ucon-bridge-rt".into())
        .spawn(move || {
            let rt = match tokio::runtime::Runtime::new() {
                Ok(rt) => rt,
                Err(e) => {
                    let _ = tx.send(Err(e.to_string()));
                    return;
                }
            };
            rt.block_on(async move {
                let cfg = BridgeConfig {
                    host: "127.0.0.1".into(),
                    port: 0, // Ephemeral port — never conflicts with `ucon serve`
                    static_dir: Some(web_dir),
                    auto_connect: true,
                };
                match bind_server(cfg).await {
                    Ok((addr, fut)) => {
                        let _ = tx.send(Ok(addr.port()));
                        let _ = fut.await;
                    }
                    Err(e) => {
                        let _ = tx.send(Err(e.to_string()));
                    }
                }
            });
        })?;

    let port = rx
        .recv()
        .map_err(|_| "bridge thread exited before binding")?
        .map_err(|e| format!("bridge start failed: {e}"))?;

    let url = format!("http://127.0.0.1:{port}/");
    let init_script = format!(
        "window.__UCON_NATIVE_APP__ = true; window.__UCON_BRIDGE_URL__ = 'http://127.0.0.1:{port}';"
    );

    let event_loop = EventLoop::new();
    let window = WindowBuilder::new()
        .with_title("ucon")
        .with_inner_size(LogicalSize::new(1300.0, 850.0))
        .with_min_inner_size(LogicalSize::new(1040.0, 680.0))
        .build(&event_loop)?;

    let _webview = WebViewBuilder::new()
        .with_url(&url)
        .with_initialization_script(&init_script)
        .with_devtools(cfg!(debug_assertions))
        .build(&window)?;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        if let Event::WindowEvent {
            event: WindowEvent::CloseRequested,
            ..
        } = event
        {
            *control_flow = ControlFlow::Exit;
        }
    });
}
