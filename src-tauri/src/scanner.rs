use crate::memory::{MemRegion, ProcessMemory};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub enum ValueType {
    I32,
    I64,
    F32,
    F64,
}

impl ValueType {
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "i32" => Some(Self::I32),
            "i64" => Some(Self::I64),
            "f32" => Some(Self::F32),
            "f64" => Some(Self::F64),
            _ => None,
        }
    }

    pub fn size(&self) -> usize {
        match self {
            Self::I32 => 4,
            Self::I64 => 8,
            Self::F32 => 4,
            Self::F64 => 8,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ScanResult {
    pub addr: u64,
    pub region: String,
    pub current_value: Vec<u8>,
}

pub struct Scanner {
    pub pm: ProcessMemory,
    pub results: Vec<ScanResult>,
    pub regions: Vec<MemRegion>,
    pub value_type: ValueType,
}

impl Scanner {
    pub fn new(pm: ProcessMemory, regions: Vec<MemRegion>) -> Self {
        Self {
            pm,
            results: Vec::new(),
            regions,
            value_type: ValueType::I32,
        }
    }

    pub fn initial_scan(&mut self, value_bytes: &[u8]) -> usize {
        self.results.clear();
        let chunk_size: u64 = 4096;

        for region in &self.regions {
            if !region.is_readable() {
                continue;
            }
            if region.path.contains("[vvar]") || region.path.contains("[vsyscall]") {
                continue;
            }

            let mut offset: u64 = 0;
            while offset < region.size {
                let addr = region.start + offset;
                let remaining = region.size - offset;
                let read_size = chunk_size.min(remaining) as usize;
                let mut buf = vec![0u8; read_size];

                if self.pm.read_at(addr, &mut buf).is_err() {
                    offset += chunk_size;
                    continue;
                }

                for i in 0..=buf.len().saturating_sub(value_bytes.len()) {
                    if buf[i..i + value_bytes.len()] == value_bytes[..] {
                        self.results.push(ScanResult {
                            addr: addr + i as u64,
                            region: region.path.clone(),
                            current_value: buf[i..i + value_bytes.len()].to_vec(),
                        });
                    }
                }
                offset += chunk_size;
            }
        }
        self.results.len()
    }

    pub fn next_scan_exact(&mut self, value_bytes: &[u8]) -> usize {
        let mut new_results = Vec::new();
        let mut buf = vec![0u8; value_bytes.len()];

        for result in &self.results {
            if self.pm.read_at(result.addr, &mut buf).is_ok() {
                if buf == value_bytes {
                    new_results.push(ScanResult {
                        addr: result.addr,
                        region: result.region.clone(),
                        current_value: buf.clone(),
                    });
                }
            }
        }
        self.results = new_results;
        self.results.len()
    }

    pub fn next_scan_increased(&mut self) -> usize {
        let size = self.value_type.size();
        let mut buf = vec![0u8; size];
        let mut new_results = Vec::new();

        for result in &self.results {
            if self.pm.read_at(result.addr, &mut buf).is_ok() {
                let increased = match self.value_type {
                    ValueType::I32 => {
                        let old =
                            i32::from_le_bytes(result.current_value[..4].try_into().unwrap());
                        let new = i32::from_le_bytes(buf[..4].try_into().unwrap());
                        new > old
                    }
                    ValueType::I64 => {
                        let old =
                            i64::from_le_bytes(result.current_value[..8].try_into().unwrap());
                        let new = i64::from_le_bytes(buf[..8].try_into().unwrap());
                        new > old
                    }
                    ValueType::F32 => {
                        let old =
                            f32::from_le_bytes(result.current_value[..4].try_into().unwrap());
                        let new = f32::from_le_bytes(buf[..4].try_into().unwrap());
                        new > old
                    }
                    ValueType::F64 => {
                        let old =
                            f64::from_le_bytes(result.current_value[..8].try_into().unwrap());
                        let new = f64::from_le_bytes(buf[..8].try_into().unwrap());
                        new > old
                    }
                };
                if increased {
                    new_results.push(ScanResult {
                        addr: result.addr,
                        region: result.region.clone(),
                        current_value: buf.clone(),
                    });
                }
            }
        }
        self.results = new_results;
        self.results.len()
    }

    pub fn next_scan_decreased(&mut self) -> usize {
        let size = self.value_type.size();
        let mut buf = vec![0u8; size];
        let mut new_results = Vec::new();

        for result in &self.results {
            if self.pm.read_at(result.addr, &mut buf).is_ok() {
                let decreased = match self.value_type {
                    ValueType::I32 => {
                        let old =
                            i32::from_le_bytes(result.current_value[..4].try_into().unwrap());
                        let new = i32::from_le_bytes(buf[..4].try_into().unwrap());
                        new < old
                    }
                    ValueType::I64 => {
                        let old =
                            i64::from_le_bytes(result.current_value[..8].try_into().unwrap());
                        let new = i64::from_le_bytes(buf[..8].try_into().unwrap());
                        new < old
                    }
                    ValueType::F32 => {
                        let old =
                            f32::from_le_bytes(result.current_value[..4].try_into().unwrap());
                        let new = f32::from_le_bytes(buf[..4].try_into().unwrap());
                        new < old
                    }
                    ValueType::F64 => {
                        let old =
                            f64::from_le_bytes(result.current_value[..8].try_into().unwrap());
                        let new = f64::from_le_bytes(buf[..8].try_into().unwrap());
                        new < old
                    }
                };
                if decreased {
                    new_results.push(ScanResult {
                        addr: result.addr,
                        region: result.region.clone(),
                        current_value: buf.clone(),
                    });
                }
            }
        }
        self.results = new_results;
        self.results.len()
    }

    pub fn next_scan_unchanged(&mut self) -> usize {
        let size = self.value_type.size();
        let mut buf = vec![0u8; size];
        let mut new_results = Vec::new();

        for result in &self.results {
            if self.pm.read_at(result.addr, &mut buf).is_ok() {
                if buf == result.current_value {
                    new_results.push(ScanResult {
                        addr: result.addr,
                        region: result.region.clone(),
                        current_value: buf.clone(),
                    });
                }
            }
        }
        self.results = new_results;
        self.results.len()
    }

    pub fn write_all(&self, data: &[u8]) -> usize {
        let mut count = 0;
        for result in &self.results {
            if self.pm.write_at(result.addr, data).is_ok() {
                count += 1;
            }
        }
        count
    }
}
