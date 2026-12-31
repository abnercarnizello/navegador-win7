//! Funções que o Servo e as bibliotecas dele importam e o Windows 7 não tem.
//!
//! O ligador resolve `__imp_X` por estes ponteiros antes de olhar as bibliotecas do Windows, então o executável sai
//! sem importar X. É a técnica do YY-Thunks. Vale em qualquer Windows: não há caminho que só rode no 7.

#![allow(non_snake_case, non_upper_case_globals)]

use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::OnceLock;
use windows_sys::Win32::Foundation::{ERROR_TIMEOUT, FILETIME, HANDLE, SetLastError, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows_sys::Win32::Security::Cryptography::{BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom};
use windows_sys::Win32::System::IO::{GetOverlappedResult, OVERLAPPED};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryA};
use windows_sys::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
use windows_sys::Win32::System::Threading::*;

type Hresult = i32;
const E_NOTIMPL: Hresult = 0x8000_4001_u32 as i32;
const CLASSE_AUSENTE: Hresult = 0x8004_0154_u32 as i32; // REGDB_E_CLASSNOTREG

macro_rules! importa {
    ($($imp:ident = $f:ident: $t:ty;)*) => { $(
        #[unsafe(no_mangle)]
        #[used]
        static $imp: $t = $f;
    )* };
}

importa! {
    __imp_WaitOnAddress = WaitOnAddress: unsafe extern "system" fn(*const c_void, *const c_void, usize, u32) -> i32;
    __imp_WakeByAddressSingle = WakeByAddressSingle: unsafe extern "system" fn(*const c_void);
    __imp_WakeByAddressAll = WakeByAddressAll: unsafe extern "system" fn(*const c_void);
    __imp_GetSystemTimePreciseAsFileTime = hora: unsafe extern "system" fn(*mut FILETIME);
    __imp_ProcessPrng = aleatorio: unsafe extern "system" fn(*mut u8, usize) -> i32;
    __imp_GetOverlappedResultEx = overlapped: unsafe extern "system" fn(HANDLE, *const OVERLAPPED, *mut u32, u32, i32) -> i32;
    __imp_RtlAddGrowableFunctionTable = tabela_de_funcoes: unsafe extern "system" fn(*mut *mut c_void, *const c_void, u32, u32, usize, usize) -> u32;
    __imp_CoTaskMemFree = co_task_mem_free: unsafe extern "system" fn(*const c_void);
    __imp_CoCreateFreeThreadedMarshaler = co_ftm: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> Hresult;
    __imp_CoIncrementMTAUsage = co_mta: unsafe extern "system" fn(*mut *mut c_void) -> Hresult;
    __imp_RoGetActivationFactory = ro_fabrica: unsafe extern "system" fn(*mut c_void, *const c_void, *mut *mut c_void) -> Hresult;
    __imp_RoOriginateErrorW = ro_erro: unsafe extern "system" fn(Hresult, u32, *const u16) -> i32;
}

/// Espera por endereço: 64 pares de trava e condição, escolhidos pelo endereço. Quem acorda acorda todos do par;
/// a API permite despertar sem motivo, e quem chama confere o valor de novo.
struct Par {
    trava: std::cell::UnsafeCell<SRWLOCK>,
    cond: std::cell::UnsafeCell<CONDITION_VARIABLE>,
}
unsafe impl Sync for Par {}
static PARES: [Par; 64] = [const {
    Par { trava: std::cell::UnsafeCell::new(SRWLOCK { Ptr: null_mut() }), cond: std::cell::UnsafeCell::new(CONDITION_VARIABLE { Ptr: null_mut() }) }
}; 64];

fn par(endereco: *const c_void) -> &'static Par {
    let a = endereco as usize;
    &PARES[(a >> 2 ^ a >> 8 ^ a >> 14) % 64]
}

// Estas três também com o nome puro: há quem as chame sem o ponteiro, e o ligador traria a importação junto.
#[unsafe(no_mangle)]
unsafe extern "system" fn WaitOnAddress(endereco: *const c_void, esperado: *const c_void, n: usize, ms: u32) -> i32 {
    unsafe {
        let igual = || match n {
            1 => endereco.cast::<u8>().read_volatile() == esperado.cast::<u8>().read(),
            2 => endereco.cast::<u16>().read_volatile() == esperado.cast::<u16>().read(),
            4 => endereco.cast::<u32>().read_volatile() == esperado.cast::<u32>().read(),
            _ => endereco.cast::<u64>().read_volatile() == esperado.cast::<u64>().read(),
        };
        let p = par(endereco);
        AcquireSRWLockExclusive(p.trava.get());
        let ok = if igual() { SleepConditionVariableSRW(p.cond.get(), p.trava.get(), ms, 0) } else { 1 };
        ReleaseSRWLockExclusive(p.trava.get());
        if ok == 0 {
            SetLastError(ERROR_TIMEOUT);
        }
        ok
    }
}

#[unsafe(no_mangle)]
unsafe extern "system" fn WakeByAddressSingle(endereco: *const c_void) {
    unsafe { WakeByAddressAll(endereco) }
}

#[unsafe(no_mangle)]
unsafe extern "system" fn WakeByAddressAll(endereco: *const c_void) {
    unsafe {
        let p = par(endereco);
        // Passar pela trava garante que ninguém está entre conferir o valor e dormir.
        AcquireSRWLockExclusive(p.trava.get());
        ReleaseSRWLockExclusive(p.trava.get());
        WakeAllConditionVariable(p.cond.get());
    }
}

unsafe extern "system" fn hora(t: *mut FILETIME) {
    unsafe { GetSystemTimeAsFileTime(t) }
}

unsafe extern "system" fn aleatorio(p: *mut u8, mut n: usize) -> i32 {
    let mut p = p;
    while n > 0 {
        let parte = n.min(u32::MAX as usize);
        // Sem aleatoriedade não há TLS seguro: melhor parar aqui.
        if unsafe { BCryptGenRandom(null_mut(), p, parte as u32, BCRYPT_USE_SYSTEM_PREFERRED_RNG) } < 0 {
            std::process::abort();
        }
        p = unsafe { p.add(parte) };
        n -= parte;
    }
    1
}

unsafe extern "system" fn overlapped(h: HANDLE, o: *const OVERLAPPED, n: *mut u32, ms: u32, alerta: i32) -> i32 {
    unsafe {
        // Só o caso em uso: operação com evento próprio.
        if ms != 0 && !(*o).hEvent.is_null() {
            match WaitForSingleObjectEx((*o).hEvent, ms, alerta) {
                WAIT_OBJECT_0 => {}
                WAIT_TIMEOUT => {
                    SetLastError(WAIT_TIMEOUT);
                    return 0;
                }
                outro => {
                    if outro != u32::MAX {
                        SetLastError(outro);
                    }
                    return 0;
                }
            }
        }
        GetOverlappedResult(h, o, n, 0)
    }
}

fn de(dll: &'static [u8], funcao: &'static [u8]) -> usize {
    unsafe { GetProcAddress(LoadLibraryA(dll.as_ptr()), funcao.as_ptr()).map_or(0, |f| f as usize) }
}

/// Registro de desempilhamento do código compilado pelo SpiderMonkey. A tabela dele tem uma entrada só e não cresce:
/// a função antiga, que existe desde o XP de 64 bits, serve.
unsafe extern "system" fn tabela_de_funcoes(saida: *mut *mut c_void, tabela: *const c_void, n: u32, _: u32, base: usize, _: usize) -> u32 {
    static F: OnceLock<usize> = OnceLock::new();
    let f = *F.get_or_init(|| de(b"kernel32.dll\0", b"RtlAddFunctionTable\0"));
    if f == 0 {
        return 0xC000_0002; // STATUS_NOT_IMPLEMENTED
    }
    let f: unsafe extern "system" fn(*const c_void, u32, u64) -> u8 = unsafe { std::mem::transmute(f) };
    unsafe {
        *saida = tabela.cast_mut();
        if f(tabela, n, base as u64) != 0 { 0 } else { 0xC000_0001 }
    }
}

// combase.dll só existe do Windows 8 em diante. O que é COM clássico está na ole32; o resto é WinRT, que o 7 não tem.

unsafe extern "system" fn co_task_mem_free(p: *const c_void) {
    static F: OnceLock<usize> = OnceLock::new();
    let f = *F.get_or_init(|| de(b"ole32.dll\0", b"CoTaskMemFree\0"));
    let f: unsafe extern "system" fn(*const c_void) = unsafe { std::mem::transmute(f) };
    unsafe { f(p) }
}

unsafe extern "system" fn co_ftm(fora: *mut c_void, saida: *mut *mut c_void) -> Hresult {
    static F: OnceLock<usize> = OnceLock::new();
    let f = *F.get_or_init(|| de(b"ole32.dll\0", b"CoCreateFreeThreadedMarshaler\0"));
    let f: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> Hresult = unsafe { std::mem::transmute(f) };
    unsafe { f(fora, saida) }
}

unsafe extern "system" fn co_mta(_: *mut *mut c_void) -> Hresult {
    E_NOTIMPL
}

unsafe extern "system" fn ro_fabrica(_: *mut c_void, _: *const c_void, saida: *mut *mut c_void) -> Hresult {
    unsafe { *saida = null_mut() };
    CLASSE_AUSENTE
}

unsafe extern "system" fn ro_erro(_: Hresult, _: u32, _: *const u16) -> i32 {
    0
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering::SeqCst};

    #[test]
    fn espera_e_acorda() {
        static V: AtomicU32 = AtomicU32::new(0);
        let e = || V.as_ptr().cast_const().cast::<c_void>();
        let zero = 0u32;
        let z = (&raw const zero).cast::<c_void>();
        // Estoura o tempo com o valor igual; volta na hora com ele diferente.
        assert_eq!(unsafe { WaitOnAddress(e(), z, 4, 20) }, 0);
        let t = std::thread::spawn(move || {
            while V.load(SeqCst) == 0 {
                let zero = 0u32;
                unsafe { WaitOnAddress(V.as_ptr().cast(), (&raw const zero).cast(), 4, INFINITE) };
            }
        });
        std::thread::sleep(std::time::Duration::from_millis(50));
        V.store(1, SeqCst);
        unsafe { WakeByAddressSingle(e()) };
        t.join().unwrap();
        assert_eq!(unsafe { WaitOnAddress(e(), z, 4, INFINITE) }, 1);
    }

    #[test]
    fn sorteia() {
        let mut b = [0u8; 64];
        assert_eq!(unsafe { aleatorio(b.as_mut_ptr(), 64) }, 1);
        assert!(b.iter().any(|&x| x != 0));
    }
}
