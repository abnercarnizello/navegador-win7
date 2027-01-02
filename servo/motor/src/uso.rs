//! Quanto cada processo usa. Serve ao relatório de memória do motor e à página de diagnóstico do navegador.

/// O que é só dele na RAM (a coluna do Gerenciador de Tarefas) e o que o sistema reservou, em bytes, e os segundos de processador.
pub struct Uso {
    pub ram: u64,
    pub reservado: u64,
    pub segundos: f64,
}

#[cfg(windows)]
pub fn uso(pid: u32) -> Option<Uso> {
    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
    use windows_sys::Win32::System::ProcessStatus::*;
    use windows_sys::Win32::System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ};
    /// A coluna só vem pronta nos Windows 10 mais novos; nos outros, conta as páginas que ninguém divide.
    unsafe fn conta(h: HANDLE) -> u64 {
        let mut v = vec![0_usize; 1 << 16];
        loop {
            if unsafe { K32QueryWorkingSet(h, v.as_mut_ptr().cast(), size_of_val(&v[..]) as u32) } != 0 {
                let n = v[0].min(v.len() - 1);
                return v[1..=n].iter().filter(|p| **p & 1 << 8 == 0).count() as u64 * 4096;
            }
            // Não coube: a primeira casa diz quantas são, e podem crescer no meio.
            let quer = v[0] + v[0] / 8;
            if quer <= v.len() || quer > 1 << 26 {
                return 0;
            }
            v.resize(quer, 0);
        }
    }
    unsafe {
        let inteiro = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, 0, pid);
        let h = if inteiro.is_null() { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) } else { inteiro };
        if h.is_null() {
            return None;
        }
        let mut m: PROCESS_MEMORY_COUNTERS_EX2 = std::mem::zeroed();
        let mut t: [FILETIME; 4] = std::mem::zeroed();
        let [a, b, c, d] = &mut t;
        let ok = [size_of_val(&m), size_of::<PROCESS_MEMORY_COUNTERS_EX>()].iter().any(|&n| K32GetProcessMemoryInfo(h, (&raw mut m).cast(), n as u32) != 0)
            && GetProcessTimes(h, a, b, c, d) != 0;
        let ram = if ok && m.PrivateWorkingSetSize == 0 { conta(h) } else { m.PrivateWorkingSetSize as u64 };
        CloseHandle(h);
        let s = |t: &FILETIME| ((t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64) as f64 / 1e7;
        ok.then(|| Uso { ram, reservado: m.PrivateUsage as u64, segundos: s(&t[2]) + s(&t[3]) })
    }
}

/// Só para conferir num Linux.
#[cfg(not(windows))]
pub fn uso(pid: u32) -> Option<Uso> {
    let m = std::fs::read_to_string(format!("/proc/{pid}/smaps_rollup")).ok()?;
    let kb = |n: &str| m.lines().find(|l| l.starts_with(n))?.split_whitespace().nth(1)?.parse::<u64>().ok();
    let t = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let t: Vec<f64> = t.rsplit(')').next()?.split_whitespace().skip(11).take(2).filter_map(|x| x.parse().ok()).collect();
    Some(Uso { ram: kb("Private_Dirty:")? << 10, reservado: kb("Rss:")? << 10, segundos: t.iter().sum::<f64>() / 100. })
}
