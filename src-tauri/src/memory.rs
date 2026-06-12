use serde::Serialize;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::unix::fs::FileExt;

#[derive(Debug, Clone, Serialize)]
pub struct MemRegion {
    pub start: u64,
    pub end: u64,
    pub size: u64,
    pub perms: String,
    pub path: String,
}

impl MemRegion {
    pub fn is_readable(&self) -> bool {
        self.perms.contains('r')
    }
}

pub struct ProcessMemory {
    pub pid: u32,
    mem_file: File,
}

pub fn read_maps(pid: u32) -> Vec<MemRegion> {
    let path = format!("/proc/{}/maps", pid);
    let content = match fs::read_to_string(&path) {
        Ok(c) => c,
        Err(_) => return Vec::new(),
    };
    let mut regions = Vec::new();
    for line in content.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 5 {
            continue;
        }
        let range: Vec<&str> = parts[0].split('-').collect();
        if range.len() != 2 {
            continue;
        }
        let start = match u64::from_str_radix(range[0], 16) {
            Ok(v) => v,
            Err(_) => continue,
        };
        let end = match u64::from_str_radix(range[1], 16) {
            Ok(v) => v,
            Err(_) => continue,
        };
        let perms = parts[1].to_string();
        let path = if parts.len() > 5 {
            parts[5..].join(" ")
        } else {
            String::new()
        };

        regions.push(MemRegion {
            start,
            end,
            size: end - start,
            perms,
            path,
        });
    }
    regions
}

impl ProcessMemory {
    pub fn open(pid: u32) -> io::Result<Self> {
        let mem_path = format!("/proc/{}/mem", pid);
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(&mem_path)
            .map_err(|e| {
                io::Error::new(
                    e.kind(),
                    format!(
                        "Cannot open /proc/{}/mem: {}. Try: echo 0 | sudo tee /proc/sys/kernel/yama/ptrace_scope && sudo setcap cap_sys_ptrace=eip $(which game-trainer)",
                        pid, e
                    ),
                )
            })?;
        Ok(Self { pid, mem_file: file })
    }

    pub fn read_at(&self, addr: u64, buf: &mut [u8]) -> io::Result<usize> {
        self.mem_file.read_at(buf, addr)
    }

    pub fn write_at(&self, addr: u64, data: &[u8]) -> io::Result<usize> {
        self.mem_file.write_at(data, addr)
    }
}
