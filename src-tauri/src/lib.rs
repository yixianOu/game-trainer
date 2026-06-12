mod memory;
mod process;
mod scanner;

use memory::ProcessMemory;
use scanner::{Scanner, ValueType};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use tauri::State;

struct AppState {
    scanner: Mutex<Option<Scanner>>,
    freeze_running: Arc<AtomicBool>,
}

fn parse_bytes(value: &str, vtype: ValueType) -> Result<Vec<u8>, String> {
    match vtype {
        ValueType::I32 => value
            .parse::<i32>()
            .map(|v| v.to_le_bytes().to_vec())
            .map_err(|e| format!("Invalid i32: {}", e)),
        ValueType::I64 => value
            .parse::<i64>()
            .map(|v| v.to_le_bytes().to_vec())
            .map_err(|e| format!("Invalid i64: {}", e)),
        ValueType::F32 => value
            .parse::<f32>()
            .map(|v| v.to_le_bytes().to_vec())
            .map_err(|e| format!("Invalid f32: {}", e)),
        ValueType::F64 => value
            .parse::<f64>()
            .map(|v| v.to_le_bytes().to_vec())
            .map_err(|e| format!("Invalid f64: {}", e)),
    }
}

fn format_value(bytes: &[u8], vtype: ValueType) -> String {
    match vtype {
        ValueType::I32 if bytes.len() >= 4 => {
            let mut b = [0u8; 4];
            b.copy_from_slice(&bytes[..4]);
            i32::from_le_bytes(b).to_string()
        }
        ValueType::I64 if bytes.len() >= 8 => {
            let mut b = [0u8; 8];
            b.copy_from_slice(&bytes[..8]);
            i64::from_le_bytes(b).to_string()
        }
        ValueType::F32 if bytes.len() >= 4 => {
            let mut b = [0u8; 4];
            b.copy_from_slice(&bytes[..4]);
            format!("{:.2}", f32::from_le_bytes(b))
        }
        ValueType::F64 if bytes.len() >= 8 => {
            let mut b = [0u8; 8];
            b.copy_from_slice(&bytes[..8]);
            format!("{:.2}", f64::from_le_bytes(b))
        }
        _ => format!("{:?}", bytes),
    }
}

#[tauri::command]
fn find_process(name: String) -> Vec<process::ProcessInfo> {
    process::find_by_name(&name)
}

#[tauri::command]
fn list_processes() -> Vec<process::ProcessInfo> {
    process::list_all()
}

#[tauri::command]
fn open_process(state: State<AppState>, pid: u32) -> Result<String, String> {
    let pm = ProcessMemory::open(pid).map_err(|e| format!("Failed to open process: {}. Try running with sudo.", e))?;
    let regions = memory::read_maps(pid);
    let scanner = Scanner::new(pm, regions);
    let region_count = scanner.regions.len();
    *state.scanner.lock().unwrap() = Some(scanner);
    Ok(format!("Connected to PID {}, {} memory regions", pid, region_count))
}

#[tauri::command]
fn close_process(state: State<AppState>) -> Result<String, String> {
    let mut guard = state.scanner.lock().unwrap();
    *guard = None;
    Ok("Disconnected".into())
}

#[tauri::command]
fn set_value_type(state: State<AppState>, vtype: String) -> Result<String, String> {
    let vt = ValueType::from_str(&vtype).ok_or("Invalid type. Use: i32, i64, f32, f64")?;
    let mut guard = state.scanner.lock().unwrap();
    match guard.as_mut() {
        Some(scanner) => {
            scanner.value_type = vt;
            Ok(format!("Type set to {:?}", vt))
        }
        None => Err("No process connected".into()),
    }
}

#[tauri::command]
fn scan(state: State<AppState>, value: String) -> Result<usize, String> {
    let mut guard = state.scanner.lock().unwrap();
    let scanner = guard.as_mut().ok_or("No process connected")?;
    let vtype = scanner.value_type;
    let bytes = parse_bytes(&value, vtype)?;
    let count = scanner.initial_scan(&bytes);
    Ok(count)
}

#[tauri::command]
fn refine(state: State<AppState>, value: String) -> Result<usize, String> {
    let mut guard = state.scanner.lock().unwrap();
    let scanner = guard.as_mut().ok_or("No process connected")?;
    let vtype = scanner.value_type;
    let bytes = parse_bytes(&value, vtype)?;
    let count = scanner.next_scan_exact(&bytes);
    Ok(count)
}

#[tauri::command]
fn scan_increased(state: State<AppState>) -> Result<usize, String> {
    let mut guard = state.scanner.lock().unwrap();
    let scanner = guard.as_mut().ok_or("No process connected")?;
    Ok(scanner.next_scan_increased())
}

#[tauri::command]
fn scan_decreased(state: State<AppState>) -> Result<usize, String> {
    let mut guard = state.scanner.lock().unwrap();
    let scanner = guard.as_mut().ok_or("No process connected")?;
    Ok(scanner.next_scan_decreased())
}

#[tauri::command]
fn scan_unchanged(state: State<AppState>) -> Result<usize, String> {
    let mut guard = state.scanner.lock().unwrap();
    let scanner = guard.as_mut().ok_or("No process connected")?;
    Ok(scanner.next_scan_unchanged())
}

#[derive(serde::Serialize)]
struct FormattedResult {
    addr: String,
    value: String,
    value_raw: String,
    region: String,
}

#[tauri::command]
fn get_results(state: State<AppState>) -> Result<Vec<FormattedResult>, String> {
    let guard = state.scanner.lock().unwrap();
    let scanner = guard.as_ref().ok_or("No process connected")?;
    let vtype = scanner.value_type;
    let results: Vec<FormattedResult> = scanner
        .results
        .iter()
        .map(|r| FormattedResult {
            addr: format!("0x{:016X}", r.addr),
            value: format_value(&r.current_value, vtype),
            value_raw: format!("{:?}", r.current_value),
            region: r.region.clone(),
        })
        .collect();
    Ok(results)
}

#[tauri::command]
fn get_result_count(state: State<AppState>) -> Result<usize, String> {
    let guard = state.scanner.lock().unwrap();
    let scanner = guard.as_ref().ok_or("No process connected")?;
    Ok(scanner.results.len())
}

#[tauri::command]
fn set_values(state: State<AppState>, value: String, indices: Vec<usize>) -> Result<String, String> {
    let guard = state.scanner.lock().unwrap();
    let scanner = guard.as_ref().ok_or("No process connected")?;
    let vtype = scanner.value_type;
    let bytes = parse_bytes(&value, vtype)?;
    let total = scanner.results.len();

    if total == 0 {
        return Err("No addresses found. Run a scan first.".into());
    }

    if indices.is_empty() {
        if total > 100 {
            return Err(format!("Too many results ({}). Select specific addresses or refine the scan first.", total));
        }
        let wrote = scanner.write_all(&bytes);
        if wrote == 0 {
            return Err("Write failed on all addresses. Check: echo 0 | sudo tee /proc/sys/kernel/yama/ptrace_scope".into());
        }

        let mut reverted = 0;
        let mut check = vec![0u8; bytes.len()];
        for r in &scanner.results {
            if scanner.pm.read_at(r.addr, &mut check).is_ok() && check != bytes {
                reverted += 1;
            }
        }
        let msg = if reverted > 0 {
            format!("Wrote to {}/{} addresses ({} reverted — game overwrites values. Use Freeze to lock.)", wrote, total, reverted)
        } else {
            format!("Wrote to {}/{} addresses", wrote, total)
        };
        return Ok(msg);
    }

    let mut count = 0;
    let mut check = vec![0u8; bytes.len()];
    let mut reverted = 0;
    for idx in &indices {
        if let Some(result) = scanner.results.get(*idx) {
            if scanner.pm.write_at(result.addr, &bytes).is_ok() {
                if scanner.pm.read_at(result.addr, &mut check).is_ok() && check != bytes {
                    reverted += 1;
                }
                count += 1;
            }
        }
    }
    if count == 0 {
        return Err("Write failed on all selected addresses. Check: echo 0 | sudo tee /proc/sys/kernel/yama/ptrace_scope".into());
    }
    let msg = if reverted > 0 {
        format!("Wrote to {}/{} addresses ({} reverted — game overwrites values. Use Freeze to lock.)", count, indices.len(), reverted)
    } else {
        format!("Wrote to {}/{} addresses", count, indices.len())
    };
    Ok(msg)
}

#[tauri::command]
fn freeze_start(
    state: State<AppState>,
    value: String,
    indices: Vec<usize>,
) -> Result<String, String> {
    if state.freeze_running.load(Ordering::SeqCst) {
        return Err("Freeze already running".into());
    }

    let (pid, addrs, bytes) = {
        let guard = state.scanner.lock().unwrap();
        let scanner = guard.as_ref().ok_or("No process connected")?;
        let vtype = scanner.value_type;
        let bytes = parse_bytes(&value, vtype)?;
        let addrs: Vec<u64> = if indices.is_empty() {
            scanner.results.iter().map(|r| r.addr).collect()
        } else {
            indices
                .iter()
                .filter_map(|&i| scanner.results.get(i).map(|r| r.addr))
                .collect()
        };
        (scanner.pm.pid, addrs, bytes)
    };

    let addr_count = addrs.len();
    state.freeze_running.store(true, Ordering::SeqCst);
    let flag = state.freeze_running.clone();

    thread::spawn(move || {
        let pm = match ProcessMemory::open(pid) {
            Ok(p) => p,
            Err(_) => return,
        };
        loop {
            if !flag.load(Ordering::SeqCst) {
                break;
            }
            for addr in &addrs {
                let _ = pm.write_at(*addr, &bytes);
            }
            thread::sleep(Duration::from_millis(50));
        }
    });

    Ok(format!("Freezing {} addresses", addr_count))
}

#[tauri::command]
fn freeze_stop(state: State<AppState>) -> Result<String, String> {
    state.freeze_running.store(false, Ordering::SeqCst);
    Ok("Freeze stopped".into())
}

#[tauri::command]
fn is_freeze_running(state: State<AppState>) -> bool {
    state.freeze_running.load(Ordering::SeqCst)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(AppState {
            scanner: Mutex::new(None),
            freeze_running: Arc::new(AtomicBool::new(false)),
        })
        .invoke_handler(tauri::generate_handler![
            find_process,
            list_processes,
            open_process,
            close_process,
            set_value_type,
            scan,
            refine,
            scan_increased,
            scan_decreased,
            scan_unchanged,
            get_results,
            get_result_count,
            set_values,
            freeze_start,
            freeze_stop,
            is_freeze_running,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
