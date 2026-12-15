use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;
struct Counting;
static CALLS: AtomicUsize = AtomicUsize::new(0);
static REQUESTED: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { grow(l.size()); unsafe { System.alloc(l) } }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 { grow(l.size()); unsafe { System.alloc_zeroed(l) } }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { LIVE.fetch_sub(l.size(), Relaxed); unsafe { System.dealloc(p, l) } }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, new: usize) -> *mut u8 {
        LIVE.fetch_sub(l.size(), Relaxed); grow(new); unsafe { System.realloc(p, l, new) }
    }
}
fn grow(size: usize) {
    CALLS.fetch_add(1, Relaxed); REQUESTED.fetch_add(size, Relaxed);
    let live = LIVE.fetch_add(size, Relaxed) + size; PEAK.fetch_max(live, Relaxed);
}
#[global_allocator] static A: Counting = Counting;
/// Run `f`, printing time, allocation calls, requested bytes and peak live heap above the start
fn measure<T>(name: &str, f: impl FnOnce() -> T) -> T {
    let (calls, requested, live) = (CALLS.load(Relaxed), REQUESTED.load(Relaxed), LIVE.load(Relaxed));
    PEAK.store(live, Relaxed);
    let start = Instant::now();
    let out = f();
    let ms = start.elapsed().as_secs_f64() * 1000.0;
    println!("metric={name}_ms value={ms:.3} unit=ms");
    println!("metric={name}_calls value={} unit=calls", CALLS.load(Relaxed) - calls);
    println!("metric={name}_requested value={} unit=B", REQUESTED.load(Relaxed) - requested);
    println!("metric={name}_peak value={} unit=B", PEAK.load(Relaxed) - live);
    out
}
use serde_json::json;
use texturecraft_engine::bake::BakeDistanceLimits;
use texturecraft_engine::geom::primitives;
use texturecraft_engine::{Session, execute};

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(|a, b| a.partial_cmp(b).unwrap());
    values[values.len() / 2]
}

#[test]
fn distance_limits_against_settings_command() {
    for (label, segments, rings) in [("525k", 1024usize, 512usize), ("2m", 2048, 1024)] {
        let mesh = primitives::sphere(1.0, segments, rings);
        println!("metric=vertices_{label} value={} unit=vertices", mesh.positions.len());
        let mut session = Session::new_project("Probe", mesh, "builtin:sphere", None, 128).unwrap();
        let mut limits = Vec::new();
        let mut settings = Vec::new();
        for i in 0..21 {
            let start = Instant::now();
            std::hint::black_box(BakeDistanceLimits::of(std::hint::black_box(&session.mesh)));
            limits.push(start.elapsed().as_secs_f64() * 1e6);
            let rays = if i % 2 == 0 { 64 } else { 128 };
            let start = Instant::now();
            execute(&mut session, "bake.settings", &json!({"ts": "all", "patch": {"maps": {"ao": {"parameters": {"rays": {"rays": rays}}}}}})).unwrap();
            settings.push(start.elapsed().as_secs_f64() * 1e6);
        }
        println!("metric=limits_{label}_us value={:.1} unit=us", median(limits));
        println!("metric=settings_{label}_us value={:.1} unit=us", median(settings));
        measure(&format!("settings_one_{label}"), || {
            execute(&mut session, "bake.settings", &json!({"ts": "all", "patch": {"maps": {"ao": {"parameters": {"rays": {"rays": 32}}}}}})).unwrap()
        });
    }
}
