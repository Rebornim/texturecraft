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
use std::fs::File;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{BufReader, BufWriter};
use texturecraft_geom::glam::Vec3;
use texturecraft_geom::{Bvh, primitives};

#[test]
fn stored_bvh_against_build() {
    for (label, segments) in [("2m", 1024usize), ("8m", 2048)] {
        let mesh = primitives::sphere(1.0, segments, segments);
        println!("metric=tris_{label} value={} unit=triangles", mesh.triangle_count());
        let built = measure(&format!("build_{label}"), || Bvh::new(&mesh));
        let path = std::env::temp_dir().join(format!("u1-probe-{label}.bvh"));
        measure(&format!("write_{label}"), || {
            let mut out = BufWriter::new(File::create(&path).unwrap());
            built.write_to(&mut out).unwrap();
            drop(out.into_inner().unwrap());
        });
        let bytes = std::fs::read(&path).unwrap();
        let mut hasher = DefaultHasher::new();
        bytes.hash(&mut hasher);
        println!("metric=stored_hash_{label} value={:016x} unit=hash", hasher.finish());
        drop(bytes);
        let len = std::fs::metadata(&path).unwrap().len();
        println!("metric=stored_len_{label} value={len} unit=B");
        let read = measure(&format!("read_{label}"), || {
            let mut input = BufReader::new(File::open(&path).unwrap());
            Bvh::read_for(&mesh, &mut input, len).unwrap()
        });
        let mut same = 0;
        for i in 0..256 {
            let origin = Vec3::new((i % 16) as f32 / 8.0 - 1.0, (i / 16) as f32 / 8.0 - 1.0, 4.0);
            if read.closest(origin, Vec3::NEG_Z, 100.0) == built.closest(origin, Vec3::NEG_Z, 100.0) { same += 1; }
        }
        println!("metric=same_hits_{label} value={same} unit=of256");
        std::fs::remove_file(&path).unwrap();
    }
}
