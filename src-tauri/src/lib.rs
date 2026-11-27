pub mod history;
pub mod monitor;
pub mod probe;
pub mod verdict;

use history::{History, Moment, Rec};
use serde::Serialize;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
use verdict::{Health, Verdict};

pub fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

#[derive(Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct SelfCost {
    pub cpu: f32,
    pub mem: u64,
    pub window_open: bool,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Now {
    pub verdict: Verdict,
    pub cost: SelfCost,
}

struct Shared {
    latest: Mutex<Option<Verdict>>,
    cost: Mutex<SelfCost>,
    history: Mutex<History>,
    level: AtomicU8,
    speed_running: AtomicBool,
}

fn tray_icon(level: u8) -> Image<'static> {
    let (r, g, b) = match level {
        0 => (34u8, 197u8, 94u8),
        1 => (245, 158, 11),
        _ => (239, 68, 68),
    };
    let mut px = vec![0u8; 32 * 32 * 4];
    for y in 0..32 {
        for x in 0..32 {
            let (dx, dy) = (x as f32 - 15.5, y as f32 - 15.5);
            let d = (dx * dx + dy * dy).sqrt();
            let i = (y * 32 + x) * 4;
            // Wi-Fi-ish arcs over a dot
            let arc = (d > 9.0 && d < 12.5 || d > 4.5 && d < 7.5) && dy < -1.0 && dx.abs() < -dy * 1.1;
            let dot = ((dx).powi(2) + (dy - 6.0).powi(2)).sqrt() < 3.2;
            if d < 15.0 {
                let (cr, cg, cb, a) = if arc || dot { (255, 255, 255, 255) } else { (r, g, b, 255) };
                px[i] = cr;
                px[i + 1] = cg;
                px[i + 2] = cb;
                px[i + 3] = if d > 14.0 { ((15.0 - d) * 255.0) as u8 } else { a };
            }
        }
    }
    Image::new_owned(px, 32, 32)
}

fn open_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    // created on demand and destroyed on close: no WebView cost while Netdoctor sits in the tray
    let _ = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("Netdoctor")
        .inner_size(1060.0, 740.0)
        .min_inner_size(780.0, 560.0)
        .build();
}

/// CPU % (whole machine) and private memory of this process and its WebView children.
struct CostMeter {
    last: Option<(u64, Instant)>,
}

impl CostMeter {
    fn measure(&mut self) -> (f32, u64) {
        use windows::Win32::Foundation::{CloseHandle, FILETIME};
        use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
        use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
        use windows::Win32::System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
        let me = std::process::id();
        let mut pids = vec![me];
        unsafe {
            if let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) {
                let mut all = Vec::new();
                let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
                if Process32FirstW(snap, &mut e).is_ok() {
                    loop {
                        all.push((e.th32ProcessID, e.th32ParentProcessID));
                        if Process32NextW(snap, &mut e).is_err() {
                            break;
                        }
                    }
                }
                let _ = CloseHandle(snap);
                let mut grew = true;
                while grew {
                    grew = false;
                    for (p, pp) in &all {
                        if pids.contains(pp) && !pids.contains(p) {
                            pids.push(*p);
                            grew = true;
                        }
                    }
                }
            }
        }
        let (mut cpu100ns, mut mem) = (0u64, 0u64);
        for pid in &pids {
            unsafe {
                let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, *pid) else { continue };
                let (mut c, mut x, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
                if GetProcessTimes(h, &mut c, &mut x, &mut k, &mut u).is_ok() {
                    let ft = |f: FILETIME| ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64;
                    cpu100ns += ft(k) + ft(u);
                }
                let mut pm = PROCESS_MEMORY_COUNTERS_EX { cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32, ..Default::default() };
                if K32GetProcessMemoryInfo(h, &mut pm as *mut _ as *mut PROCESS_MEMORY_COUNTERS, pm.cb).as_bool() {
                    mem += pm.PrivateUsage as u64;
                }
                let _ = CloseHandle(h);
            }
        }
        let now = Instant::now();
        let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) as f64;
        let pct = match self.last {
            Some((c0, t0)) if cpu100ns >= c0 => (cpu100ns - c0) as f64 / (now.duration_since(t0).as_nanos() as f64 / 100.0) / cores * 100.0,
            _ => 0.0,
        };
        self.last = Some((cpu100ns, now));
        (pct as f32, mem)
    }
}

fn sampler_loop(app: AppHandle, shared: Arc<Shared>) {
    let mut mon = monitor::Monitor::new();
    let mut meter = CostMeter { last: None };
    let mut n: u64 = 0;
    loop {
        let t0 = Instant::now();
        let v = verdict::judge(&mon.tick());
        let lv = match v.health {
            Health::Good => 0,
            Health::Degraded => 1,
            Health::Down => 2,
        };
        if let Some(tray) = app.tray_by_id("tray") {
            if shared.level.swap(lv, Ordering::Relaxed) != lv || n == 0 {
                let _ = tray.set_icon(Some(tray_icon(lv)));
            }
            let tip: String = format!("Netdoctor · {}", v.headline).chars().take(120).collect();
            let _ = tray.set_tooltip(Some(tip));
        }
        if n % 5 == 0 {
            let (cpu, mem) = meter.measure();
            *shared.cost.lock().unwrap() = SelfCost { cpu, mem, window_open: app.get_webview_window("main").is_some() };
        }
        {
            let mut h = shared.history.lock().unwrap();
            h.push(Rec::from(&v));
            if n % 20 == 0 {
                h.flush();
            }
        }
        if app.get_webview_window("main").is_some() {
            let _ = app.emit_to("main", "now", Now { verdict: v.clone(), cost: shared.cost.lock().unwrap().clone() });
        }
        *shared.latest.lock().unwrap() = Some(v);
        n += 1;
        std::thread::sleep(monitor::TICK.saturating_sub(t0.elapsed()));
    }
}

// ---------------------------------------------------------------- commands

#[tauri::command]
fn get_now(state: tauri::State<'_, Arc<Shared>>) -> Option<Now> {
    let v = state.latest.lock().unwrap().clone()?;
    Some(Now { verdict: v, cost: state.cost.lock().unwrap().clone() })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Timeline {
    /// [t, health, routerMs, internetMs, internetLoss, dnsMs, signal, rx (tenths of Mbps)]; 65535/255 = none
    points: Vec<[u32; 8]>,
    moments: Vec<Moment>,
    from: u32,
    to: u32,
}

#[tauri::command]
fn get_timeline(hours: u32, state: tauri::State<'_, Arc<Shared>>) -> Timeline {
    let to = (now_ms() / 1000) as u32;
    let from = to.saturating_sub(hours.clamp(1, 168) * 3600);
    let h = state.history.lock().unwrap();
    let bucket = ((to - from) / 720).max(3);
    let mut points: Vec<[u32; 8]> = Vec::new();
    for r in h.range(from) {
        let b = r.t - r.t % bucket;
        let p = [b, r.health as u32, r.router_ms as u32, r.inet_ms as u32, r.inet_loss as u32, r.dns_ms as u32, r.signal as u32, r.rx as u32];
        match points.last_mut() {
            // keep the worst value per bucket so problems stay visible
            Some(last) if last[0] == b => {
                last[1] = last[1].max(p[1]);
                for i in [2, 3, 5] {
                    last[i] = if last[i] == 65535 { p[i] } else if p[i] == 65535 { last[i] } else { last[i].max(p[i]) };
                }
                last[4] = last[4].max(p[4]);
                last[6] = if last[6] == 255 { p[6] } else if p[6] == 255 { last[6] } else { last[6].min(p[6]) };
                last[7] = last[7].max(p[7]);
            }
            _ => points.push(p),
        }
    }
    Timeline { points, moments: h.moments(from, 15), from, to }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SpeedResult {
    mbps: f64,
    bytes: u64,
    seconds: f64,
    server: String,
}

/// Manual download test: ~25 MB from Cloudflare's speed endpoint (stops early after 12 s).
#[tauri::command]
async fn speed_test(state: tauri::State<'_, Arc<Shared>>) -> Result<SpeedResult, String> {
    if state.speed_running.swap(true, Ordering::SeqCst) {
        return Err("A speed test is already running.".into());
    }
    let res = tauri::async_runtime::spawn_blocking(|| -> Result<SpeedResult, String> {
        use std::io::Read;
        let agent = ureq::AgentBuilder::new().timeout_connect(std::time::Duration::from_secs(5)).timeout_read(std::time::Duration::from_secs(10)).build();
        // warm-up connection (TLS handshake) so it doesn't count against the measurement
        let _ = agent.get("https://speed.cloudflare.com/__down?bytes=1000").call();
        let resp = agent.get("https://speed.cloudflare.com/__down?bytes=25000000").call().map_err(|e| format!("Couldn't reach the speed-test server: {e}"))?;
        let mut reader = resp.into_reader();
        let mut buf = vec![0u8; 64 * 1024];
        let t0 = Instant::now();
        let mut total = 0u64;
        loop {
            let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 || t0.elapsed().as_secs_f64() > 12.0 {
                total += n as u64;
                break;
            }
            total += n as u64;
        }
        let secs = t0.elapsed().as_secs_f64().max(0.001);
        Ok(SpeedResult { mbps: total as f64 * 8.0 / secs / 1e6, bytes: total, seconds: secs, server: "speed.cloudflare.com".into() })
    })
    .await;
    // always release the flag, even if the worker panicked
    state.speed_running.store(false, Ordering::SeqCst);
    res.map_err(|e| e.to_string())?
}

#[tauri::command]
fn open_network_settings() {
    let _ = tauri_plugin_opener::open_url("ms-settings:network-status", None::<&str>);
}

#[tauri::command]
fn quit(app: AppHandle) {
    if let Some(s) = app.try_state::<Arc<Shared>>() {
        s.history.lock().unwrap().flush();
    }
    app.exit(0);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| open_window(app)))
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let dir = app.path().app_data_dir().unwrap_or_else(|_| std::env::temp_dir().join("Netdoctor"));
            let shared = Arc::new(Shared {
                latest: Mutex::new(None),
                cost: Mutex::new(SelfCost::default()),
                history: Mutex::new(History::open(&dir.join("history"))),
                level: AtomicU8::new(0),
                speed_running: AtomicBool::new(false),
            });
            app.manage(shared.clone());
            let open_i = MenuItem::with_id(app, "open", "Open Netdoctor", true, None::<&str>)?;
            let net_i = MenuItem::with_id(app, "net", "Windows network settings", true, None::<&str>)?;
            let quit_i = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            TrayIconBuilder::with_id("tray")
                .icon(tray_icon(0))
                .tooltip("Netdoctor")
                .menu(&Menu::with_items(app, &[&open_i, &net_i, &quit_i])?)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, e| match e.id.as_ref() {
                    "open" => open_window(app),
                    "net" => open_network_settings(),
                    "quit" => quit(app.clone()),
                    _ => {}
                })
                .on_tray_icon_event(|tray, e| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                        open_window(tray.app_handle());
                    }
                })
                .build(app)?;
            let h = app.handle().clone();
            std::thread::Builder::new().name("monitor".into()).spawn(move || sampler_loop(h, shared))?;
            if !std::env::args().any(|a| a == "--minimized") {
                open_window(app.handle());
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![get_now, get_timeline, speed_test, open_network_settings, quit])
        .build(tauri::generate_context!())
        .expect("error while building Netdoctor")
        .run(|_app, e| {
            if let tauri::RunEvent::ExitRequested { api, code: None, .. } = e {
                api.prevent_exit();
            }
        });
}
