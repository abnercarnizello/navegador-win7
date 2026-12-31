//! DIAGNÓSTICO LOCAL: amostra 1 alocação a cada ~PASSO bytes, com a pilha, e grava as vivas.
use std::alloc::{GlobalAlloc, Layout};
use std::cell::Cell;
use std::collections::HashMap;
use std::io::Write;
use std::os::raw::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
const PASSO: usize = 16 << 10;
const N: usize = 1 << 22;
static FILTRO: [AtomicU32; N] = [const { AtomicU32::new(0) }; N];
static VIVAS: Mutex<Option<HashMap<usize, (usize, Vec<usize>)>>> = Mutex::new(None);
thread_local! { static DENTRO: Cell<bool> = const { Cell::new(false) }; static FALTA: Cell<usize> = const { Cell::new(PASSO) }; }
#[derive(Default)]
pub struct AccountingAlloc<A> { a: A }
fn h(p: usize) -> usize { (p >> 3).wrapping_mul(0x9E3779B97F4A7C15) >> 42 }
impl<A> AccountingAlloc<A> {
    pub const fn with_allocator(a: A) -> Self { Self { a } }
    pub(crate) fn disable(&self) {}
    pub(crate) fn note_allocation(&self, _: *const c_void, _: usize) {}
    pub(crate) fn enclosing_size(&self, p: *const c_void) -> (*const c_void, usize) { (p, 0) }
    pub(crate) fn dump_unmeasured_allocations(&self, mut w: impl Write) {
        DENTRO.with(|d| d.set(true));
        let mut s: HashMap<Vec<usize>, usize> = HashMap::new();
        if let Some(v) = VIVAS.lock().unwrap().as_ref() { for (t, p) in v.values() { *s.entry(p.clone()).or_default() += t; } }
        for (p, t) in s { let _ = write!(w, "{t}"); for i in p { let _ = write!(w, " {i:x}"); } let _ = writeln!(w); }
        DENTRO.with(|d| d.set(false));
    }
    fn nova(&self, p: *mut u8, t: usize) {
        let _ = FALTA.try_with(|f| {
            if f.get() > t { f.set(f.get() - t); return; }
            f.set(PASSO);
            let _ = DENTRO.try_with(|d| {
                if d.replace(true) { return; }
                let mut q = Vec::with_capacity(60);
                backtrace::trace(|x| { q.push(x.ip() as usize); q.len() < 60 });
                VIVAS.lock().unwrap().get_or_insert_default().insert(p as usize, (t.max(PASSO), q));
                FILTRO[h(p as usize) % N].fetch_add(1, Ordering::Relaxed);
                d.set(false);
            });
        });
    }
    fn some(&self, p: *mut u8) {
        if FILTRO[h(p as usize) % N].load(Ordering::Relaxed) == 0 { return; }
        let _ = DENTRO.try_with(|d| {
            if d.replace(true) { return; }
            if VIVAS.lock().unwrap().as_mut().is_some_and(|v| v.remove(&(p as usize)).is_some()) { FILTRO[h(p as usize) % N].fetch_sub(1, Ordering::Relaxed); }
            d.set(false);
        });
    }
}
unsafe impl<A: GlobalAlloc> GlobalAlloc for AccountingAlloc<A> {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { let p = unsafe { self.a.alloc(l) }; self.nova(p, l.size()); p }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 { let p = unsafe { self.a.alloc_zeroed(l) }; self.nova(p, l.size()); p }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { self.some(p); unsafe { self.a.dealloc(p, l) } }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 { self.some(p); let q = unsafe { self.a.realloc(p, l, n) }; self.nova(q, n); q }
}
