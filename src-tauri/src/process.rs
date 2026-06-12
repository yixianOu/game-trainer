use serde::Serialize;
use std::fs;

#[derive(Debug, Clone, Serialize)]
pub struct ProcessInfo {
    pub pid: u32,
    pub name: String,
    pub cmdline: String,
}

pub fn list_all() -> Vec<ProcessInfo> {
    let mut procs = Vec::new();
    let proc_dir = match fs::read_dir("/proc") {
        Ok(d) => d,
        Err(_) => return procs,
    };
    for entry in proc_dir.flatten() {
        let fname = entry.file_name();
        let pid: u32 = match fname.to_string_lossy().parse() {
            Ok(p) => p,
            Err(_) => continue,
        };
        let base = std::path::PathBuf::from("/proc").join(&fname);

        let name = fs::read_to_string(base.join("comm"))
            .unwrap_or_default()
            .trim()
            .to_string();

        let cmdline = fs::read_to_string(base.join("cmdline"))
            .unwrap_or_default()
            .replace('\0', " ")
            .trim()
            .to_string();

        procs.push(ProcessInfo { pid, name, cmdline });
    }
    procs
}

pub fn find_by_name(name: &str) -> Vec<ProcessInfo> {
    let lower = name.to_lowercase();
    list_all()
        .into_iter()
        .filter(|p| {
            p.name.to_lowercase().contains(&lower)
                || p.cmdline.to_lowercase().contains(&lower)
        })
        .collect()
}
