//! a6 optimization probe for feat/hdri-pass (lives only on probe/feat/hdri-pass): peak heap, allocation, time and output
//! hashes of PreparedEnvironment::new on 4K starter files and on synthetic images around the backdrop limits

use std::alloc::{GlobalAlloc, Layout, System};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

use texturecraft_compose::ImageRes;
use texturecraft_render::ibl::PreparedEnvironment;

struct Counting;
static CALLS: AtomicUsize = AtomicUsize::new(0);
static REQUESTED: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        grow(l.size());
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        grow(l.size());
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size(), Relaxed);
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, new: usize) -> *mut u8 {
        LIVE.fetch_sub(l.size(), Relaxed);
        grow(new);
        unsafe { System.realloc(p, l, new) }
    }
}
fn grow(size: usize) {
    CALLS.fetch_add(1, Relaxed);
    REQUESTED.fetch_add(size, Relaxed);
    let live = LIVE.fetch_add(size, Relaxed) + size;
    PEAK.fetch_max(live, Relaxed);
}
#[global_allocator]
static A: Counting = Counting;

fn metric(item: &str, name: &str, value: impl std::fmt::Display, unit: &str) {
    let version = std::env::var("PROBE_VERSION").unwrap_or_default();
    println!("metric={name} item={item} version={version} value={value} unit={unit}");
}

fn hash(prepared: &PreparedEnvironment) -> u64 {
    let mut hasher = DefaultHasher::new();
    prepared.levels.hash(&mut hasher);
    prepared.backdrop_levels.hash(&mut hasher);
    prepared.is_image.hash(&mut hasher);
    format!("{:?} {:?}", prepared.curve, prepared.light).hash(&mut hasher);
    for coefficient in prepared.sh.iter().flatten() {
        coefficient.to_bits().hash(&mut hasher);
    }
    hasher.finish()
}

fn measure(item: &str, name: &str, image: &ImageRes) {
    let (calls, requested, base) = (CALLS.load(Relaxed), REQUESTED.load(Relaxed), LIVE.load(Relaxed));
    PEAK.store(base, Relaxed);
    let start = Instant::now();
    let prepared = PreparedEnvironment::new(name, Some(image));
    let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
    let peak = PEAK.load(Relaxed) - base;
    let retained = LIVE.load(Relaxed) - base;
    let (calls, requested) = (CALLS.load(Relaxed) - calls, REQUESTED.load(Relaxed) - requested);
    let levels: Vec<String> = prepared.levels.iter().map(|level| format!("{}x{}", level.0, level.1)).collect();
    metric(item, "levels", format!("{}:{}", prepared.backdrop_levels, levels.join(",")), "-");
    metric(item, "hash", format!("{:016x}", hash(&prepared)), "-");
    metric(item, "prepare_ms", format!("{elapsed_ms:.1}"), "ms");
    metric(item, "peak_heap", peak, "B");
    metric(item, "requested", requested, "B");
    metric(item, "alloc_calls", calls, "calls");
    metric(item, "retained", retained, "B");
    drop(prepared);
    metric(item, "live_after_drop", LIVE.load(Relaxed) as i64 - base as i64, "B");
}

/// A deterministic HDR test image: smooth sky with noise and a few hot texels
fn synthetic(width: u32, height: u32) -> ImageRes {
    let mut state = 0x9e37_79b9_u32;
    let rgba = (0..width * height)
        .map(|i| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            let noise = (state >> 8) as f32 / (1 << 24) as f32;
            let y = (i / width) as f32 / height as f32;
            let hot = if state % 50_000 == 0 { 400.0 } else { 0.0 };
            [0.2 + 2.0 * (1.0 - y) * noise + hot, 0.3 + noise, 0.5 * (1.0 - y) + 0.1 * noise, 1.0]
        })
        .collect();
    ImageRes::new(width, height, rgba, false)
}

#[test]
fn zz_probe() {
    println!("start");
    let dir = PathBuf::from(std::env::var("PROBE_ENV_DIR").expect("PROBE_ENV_DIR"));
    for (stem, name) in [("venice_sunset", "Venice Sunset"), ("satara_night", "Satara Night"), ("hangar_interior", "Hangar Interior"), ("three_point_studio", "Three-Point Studio")] {
        let bytes = std::fs::read(dir.join(format!("{stem}_4k.hdr"))).expect(stem);
        let decoded = texturecraft_formats::decode_image_within(&bytes, 4096 * 2048).expect(stem);
        drop(bytes);
        let image = ImageRes::new(decoded.width, decoded.height, decoded.rgba, false);
        measure(stem, name, &image);
    }
    for (width, height) in [(4096, 2048), (3000, 1500), (4095, 2047), (6000, 3000), (4352, 256), (4000, 100), (2048, 1024)] {
        let image = synthetic(width, height);
        measure(&format!("synthetic_{width}x{height}"), "resource:probe", &image);
    }
}
