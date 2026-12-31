use anyhow::Result;
use serde::Serialize;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use windows::{
    Win32::{
        Foundation::CloseHandle,
        System::{ProcessStatus::*, Threading::*},
    },
    core::Interface,
};

#[derive(Serialize)]
pub struct Process {
    pub pid: u32,
    pub name: &'static str,
    pub memory: Option<Memory>,
}

#[derive(Serialize)]
pub struct Memory {
    pub private: usize,
    pub resident: usize,
}

fn memory(pid: u32) -> Option<Memory> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, false, pid).ok()?;
        let mut counters = PROCESS_MEMORY_COUNTERS_EX::default();
        let size = std::mem::size_of_val(&counters) as u32;
        counters.cb = size;
        let result = GetProcessMemoryInfo(
            handle,
            (&mut counters as *mut PROCESS_MEMORY_COUNTERS_EX).cast(),
            size,
        );
        let _ = CloseHandle(handle);
        result.ok()?;
        Some(Memory {
            private: counters.PrivateUsage,
            resident: counters.WorkingSetSize,
        })
    }
}

pub fn snapshot(env: &ICoreWebView2Environment) -> Result<Vec<Process>> {
    let pid = std::process::id();
    let mut rows = vec![Process {
        pid,
        name: "Orbit",
        memory: memory(pid),
    }];
    unsafe {
        let list = env.cast::<ICoreWebView2Environment8>()?.GetProcessInfos()?;
        let mut count = 0;
        list.Count(&mut count)?;
        for index in 0..count {
            let info = list.GetValueAtIndex(index)?;
            let mut id = 0;
            let mut kind = COREWEBVIEW2_PROCESS_KIND_BROWSER;
            info.ProcessId(&mut id)?;
            info.Kind(&mut kind)?;
            if id <= 0 || rows.iter().any(|p| p.pid == id as u32) {
                continue;
            }
            let name = match kind {
                COREWEBVIEW2_PROCESS_KIND_BROWSER => "WebView2 browser",
                COREWEBVIEW2_PROCESS_KIND_RENDERER => "Page renderer",
                COREWEBVIEW2_PROCESS_KIND_GPU => "Graphics",
                COREWEBVIEW2_PROCESS_KIND_UTILITY => "Utility",
                COREWEBVIEW2_PROCESS_KIND_SANDBOX_HELPER => "Sandbox helper",
                _ => "WebView2 service",
            };
            rows.push(Process {
                pid: id as u32,
                name,
                memory: memory(id as u32),
            });
        }
    }
    rows[1..].sort_by_key(|p| p.pid);
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_own_process_and_handles_missing_process() {
        let current = memory(std::process::id()).expect("Current process is readable");
        assert!(current.private > 0 && current.resident > 0);
        assert!(memory(0).is_none());
    }
}
