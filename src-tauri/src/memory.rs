use serde::Serialize;
use std::mem::{size_of, zeroed};
use windows_sys::Win32::{
    Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
    System::{
        Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
        },
        ProcessStatus::K32EmptyWorkingSet,
        SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
        Threading::{GetCurrentProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_QUOTA},
    },
};

#[derive(Serialize)]
pub struct MemStatus {
    pub total: u64,
    pub avail: u64,
    pub percent: u32,
}

#[derive(Serialize)]
pub struct TrimResult {
    pub freed: u64,
    pub processes: u32,
}

pub fn status() -> MemStatus {
    unsafe {
        let mut m: MEMORYSTATUSEX = zeroed();
        m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        GlobalMemoryStatusEx(&mut m);
        MemStatus { total: m.ullTotalPhys, avail: m.ullAvailPhys, percent: m.dwMemoryLoad }
    }
}

pub fn trim_self() {
    unsafe {
        K32EmptyWorkingSet(GetCurrentProcess());
    }
}

pub fn trim() -> TrimResult {
    let before = status().avail;
    let mut processes = 0;
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return TrimResult { freed: 0, processes: 0 };
        }
        let mut e: PROCESSENTRY32W = zeroed();
        e.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = Process32FirstW(snap, &mut e);
        while ok != 0 {
            if e.th32ProcessID > 4 {
                let h = OpenProcess(PROCESS_SET_QUOTA | PROCESS_QUERY_LIMITED_INFORMATION, 0, e.th32ProcessID);
                if !h.is_null() {
                    if K32EmptyWorkingSet(h) != 0 {
                        processes += 1;
                    }
                    CloseHandle(h);
                }
            }
            ok = Process32NextW(snap, &mut e);
        }
        CloseHandle(snap);
    }
    TrimResult { freed: status().avail.saturating_sub(before), processes }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_memory_and_trims_without_error() {
        let s = status();
        assert!(s.total > 0 && s.avail <= s.total && s.percent <= 100);
        assert!(trim().processes > 0);
    }
}
