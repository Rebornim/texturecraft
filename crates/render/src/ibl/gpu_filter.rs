//! An image environment's rough levels filtered on the GPU: the CPU filter's lobes, taps and source pyramid, read back as levels

use std::sync::OnceLock;

use super::{EnvImage, Stop, image_level_lobes, prepared_environment::pack, pyramid_len};
use crate::cached_pipelines::CachedPipelines as _;
use crate::readback::Readback;

/// Width and height of a workgroup of both entries in environment_filter.wgsl
const WORKGROUP_SIDE: u32 = 8;

/// The image filter's rough levels on one device; the CPU filter stays the oracle and the route when this one can't run
pub struct GpuImageFilter {
    device: wgpu::Device,
    queue: wgpu::Queue,
    /// The halving and filtering pipelines, built on first use; None once they failed to build
    pipelines: OnceLock<Option<(wgpu::ComputePipeline, wgpu::ComputePipeline)>>,
}

impl GpuImageFilter {
    /// The filter for `device`, or None where the CPU filter is the better route: in the browser, on a software adapter, or without the compute limits it needs
    pub fn for_device(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<GpuImageFilter> {
        let software = device.adapter_info().device_type == wgpu::DeviceType::Cpu;
        (!cfg!(target_arch = "wasm32") && !software && Self::fits(device)).then(|| Self::on(device, queue))
    }

    /// The filter on `device` whatever its adapter (tests compare it with the CPU filter on a software one too)
    pub(crate) fn on(device: &wgpu::Device, queue: &wgpu::Queue) -> GpuImageFilter {
        GpuImageFilter { device: device.clone(), queue: queue.clone(), pipelines: OnceLock::new() }
    }

    fn fits(device: &wgpu::Device) -> bool {
        let limits = device.limits();
        limits.max_compute_workgroup_size_x >= WORKGROUP_SIDE
            && limits.max_compute_workgroup_size_y >= WORKGROUP_SIDE
            && limits.max_compute_invocations_per_workgroup >= WORKGROUP_SIDE * WORKGROUP_SIDE
            && limits.max_storage_textures_per_shader_stage > 0
            && limits.max_storage_buffers_per_shader_stage > 0
    }

    /// Levels 1 to `levels - 1` of the image filter from `source`; None when the device refuses, so the CPU filters instead. Once `stop` says so the levels read back so far are given (an incomplete chain the caller drops)
    pub(super) fn rough_levels(&self, source: &EnvImage, levels: u32, stop: Stop) -> Option<Vec<EnvImage>> {
        if stop() {
            return Some(Vec::new());
        }

        let pipelines = self.pipelines()?;
        let dispatched = crate::gpu_trace::scoped(&self.device, "environment filter", || self.dispatch(source, levels, pipelines));
        let targets = match dispatched {
            Ok(targets) => targets,
            Err(error) => {
                log::warn!("The environment's lighting is filtered on the CPU: the GPU refused ({error})");
                return None;
            }
        };

        let mut rough_levels = Vec::with_capacity(targets.len());
        for target in &targets {
            if stop() {
                break;
            }

            let Some((width, height, bytes)) = Readback::blocking_level(&self.device, &self.queue, target, 0) else {
                log::warn!("The environment's lighting is filtered on the CPU: its GPU levels could not be read");
                return None;
            };

            let data = bytes
                .as_chunks::<8>()
                .0
                .iter()
                .map(|texel| std::array::from_fn(|c| half::f16::from_le_bytes([texel[2 * c], texel[2 * c + 1]]).to_f32()))
                .collect();
            rough_levels.push(EnvImage { width, height, data });
        }
        Some(rough_levels)
    }

    fn pipelines(&self) -> Option<&(wgpu::ComputePipeline, wgpu::ComputePipeline)> {
        let built = self.pipelines.get_or_init(|| {
            let built = crate::gpu_trace::scoped(&self.device, "environment filter pipeline", || {
                let module = self.device.create_shader_module(wgpu::ShaderModuleDescriptor {
                    label: Some("tc_environment_filter"),
                    source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/environment_filter.wgsl").into()),
                });
                let pipeline = |entry| {
                    self.device.cached_compute_pipeline(wgpu::ComputePipelineDescriptor {
                        label: Some("tc_environment_filter"),
                        layout: None,
                        module: &module,
                        entry_point: Some(entry),
                        compilation_options: Default::default(),
                        cache: None,
                    })
                };
                (pipeline("halve"), pipeline("filter_level"))
            });
            built.map_err(|error| log::warn!("The environment's lighting is filtered on the CPU: {error}")).ok()
        });
        built.as_ref()
    }

    /// Uploads `source`, builds its pyramid and filters each rough level into its own texture, all in one submission
    fn dispatch(&self, source: &EnvImage, levels: u32, (halve, filter): &(wgpu::ComputePipeline, wgpu::ComputePipeline)) -> Vec<wgpu::Texture> {
        let device = &self.device;
        let pyramid_levels = pyramid_len(source.width) as u32;
        let pyramid = half_float_texture(
            device,
            (source.width, source.height),
            pyramid_levels,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::COPY_DST,
        );
        crate::renderer::upload_environment_level(&self.queue, &pyramid, 0, source.width, &pack(source.data.iter().copied()));

        let view = |level: Option<u32>| {
            pyramid.create_view(&wgpu::TextureViewDescriptor { base_mip_level: level.unwrap_or(0), mip_level_count: level.map(|_| 1), ..Default::default() })
        };
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("tc_environment_filter") });
        for level in 1..pyramid_levels {
            let (finer, coarser) = (view(Some(level - 1)), view(Some(level)));
            let entries = [
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&finer) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&coarser) },
            ];
            let size = ((source.width >> level).max(1), (source.height >> level).max(1));
            record_pass(&mut encoder, device, halve, &entries, size);
        }

        let whole = view(None);
        let top_lod = pyramid_levels.saturating_sub(1) as f32;
        let targets: Vec<_> = image_level_lobes(source.width, source.height, levels)
            .into_iter()
            .map(|(size, lobe)| {
                let mut taps = lobe.taps(source.width as f32 * source.height as f32, top_lod);
                // A lobe with no light-carrying tap still binds a buffer: one the shader skips
                if taps.is_empty() {
                    taps.push([0.0; 4]);
                }

                let tap_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("tc_environment_taps"),
                    size: std::mem::size_of_val(taps.as_slice()) as u64,
                    usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.queue.write_buffer(&tap_buffer, 0, bytemuck::cast_slice(&taps));
                let target = half_float_texture(device, size, 1, wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::COPY_SRC);
                let target_view = target.create_view(&wgpu::TextureViewDescriptor::default());
                let entries = [
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&whole) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&target_view) },
                    wgpu::BindGroupEntry { binding: 2, resource: tap_buffer.as_entire_binding() },
                ];
                record_pass(&mut encoder, device, filter, &entries, size);
                target
            })
            .collect();
        self.queue.submit([encoder.finish()]);
        targets
    }
}

/// An f16 RGBA texture `size` big with `levels` mips
fn half_float_texture(device: &wgpu::Device, (width, height): (u32, u32), levels: u32, usage: wgpu::TextureUsages) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("tc_environment_filter"),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba16Float,
        usage,
        view_formats: &[],
    })
}

/// Records one pass of `pipeline` over a `width`×`height` result
fn record_pass(
    encoder: &mut wgpu::CommandEncoder,
    device: &wgpu::Device,
    pipeline: &wgpu::ComputePipeline,
    entries: &[wgpu::BindGroupEntry],
    (width, height): (u32, u32),
) {
    let bind =
        device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("tc_environment_filter"), layout: &pipeline.get_bind_group_layout(0), entries });
    let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("tc_environment_filter"), timestamp_writes: None });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, &bind, &[]);
    pass.dispatch_workgroups(width.div_ceil(WORKGROUP_SIDE), height.div_ceil(WORKGROUP_SIDE), 1);
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::headless::Headless;
    use crate::ibl::{NEVER, PreparedEnvironment, dir_of, environment, image_levels, prefilter_image};
    use texturecraft_compose::ImageRes;

    /// A drawn sky with HDR spots at the longitude seam, a pole and in the open, where wrapping, clamping and trilinear reads differ most
    fn sky(width: u32) -> EnvImage {
        let mut sky = environment("Sunset", width);
        let (w, h) = (sky.width as usize, sky.height as usize);
        for (x, y, value) in [(0, h / 3, [240.0, 105.0, 8.0]), (w - 1, h / 3, [180.0, 90.0, 20.0]), (w / 2, 0, [32.0, 80.0, 190.0]), (w / 3, h / 2, [900.0; 3])]
        {
            sky.data[y * w + x] = value;
        }
        sky
    }

    /// `source` read bilinearly at `width`×`height`
    fn resampled(source: &EnvImage, width: u32, height: u32) -> EnvImage {
        let at = |i: u32| dir_of(((i % width) as f32 + 0.5) / width as f32, ((i / width) as f32 + 0.5) / height as f32);
        EnvImage { width, height, data: (0..width * height).map(|i| source.sample(at(i)).to_array()).collect() }
    }

    /// The GPU's rough levels of a power-of-two and an odd-sized image match the CPU filter's within half-float and GPU trigonometry error, at the same sizes
    #[test]
    fn gpu_rough_levels_follow_the_cpu_filter() {
        // Half-float storage of the pyramid and the levels: an absolute allowance for dark texels, a relative one for bright
        const ABSOLUTE_TOLERANCE: f32 = 0.025;
        const RELATIVE_TOLERANCE: f32 = 0.015;
        // A GPU's trigonometry turns a tap a hair off the CPU's direction, moving a sliver of the brightest light onto dark neighbours
        const PEAK_TOLERANCE: f32 = 0.001;
        let Some(h) = Headless::for_required_tests() else { return };
        let gpu = GpuImageFilter::on(&h.device, &h.queue);
        for source in [sky(256), resampled(&sky(256), 300, 131)] {
            let levels = image_levels(source.height);
            let expected = prefilter_image(source.clone(), levels, None, NEVER);
            let filtered = gpu.rough_levels(&source, levels, NEVER).expect("the GPU route ran");

            assert_eq!(filtered.len() as u32, levels - 1);
            for (l, (got, want)) in (1..).zip(filtered.iter().zip(&expected[1..])) {
                assert_eq!((got.width, got.height), (want.width, want.height), "level {l} of {}x{}", source.width, source.height);
                let peak = want.data.iter().flatten().fold(0.0f32, |peak, v| peak.max(*v));
                let worst = got
                    .data
                    .iter()
                    .zip(&want.data)
                    .flat_map(|(g, w)| g.iter().zip(w))
                    .map(|(g, w)| (g - w).abs() - RELATIVE_TOLERANCE * w.abs())
                    .fold(f32::MIN, f32::max);
                eprintln!("{}x{} level {l}: worst excess over the relative allowance {worst:.5} (peak {peak:.1})", source.width, source.height);
                assert!(
                    worst <= ABSOLUTE_TOLERANCE + PEAK_TOLERANCE * peak,
                    "level {l} of {}x{} leaves the CPU filter by {worst}",
                    source.width,
                    source.height
                );
            }
        }
    }

    /// A filter stopped after its first GPU level gives no environment: the incomplete chain is never shown
    #[test]
    fn a_gpu_filter_stopped_midway_gives_no_environment() {
        let Some(h) = Headless::for_required_tests() else { return };
        let gpu = GpuImageFilter::on(&h.device, &h.queue);
        let sky = ImageRes::new(256, 128, sky(256).data.iter().map(|&[r, g, b]| [r, g, b, 1.0]).collect(), false);
        // Asked once before the dispatch and once per level read back: true from the second level on
        let asked = std::sync::atomic::AtomicU32::new(0);
        let stop_after_one_level = || asked.fetch_add(1, std::sync::atomic::Ordering::Relaxed) >= 2;

        assert!(PreparedEnvironment::new_unless("resource:sky", Some(&sky), Some(&gpu), &stop_after_one_level).is_none());
        assert!(PreparedEnvironment::new_unless("resource:sky", Some(&sky), Some(&gpu), NEVER).is_some());
    }

    /// Image filter time, CPU vs GPU, for a 2K and a 1K image: `cargo test -p texturecraft-render --release --lib -- --ignored --nocapture bench_image_filter_routes`
    #[test]
    #[ignore = "release timing of the image filter's two routes"]
    fn bench_image_filter_routes() {
        let Some(h) = Headless::for_required_tests() else { return };
        let gpu = GpuImageFilter::on(&h.device, &h.queue);
        println!("adapter: {}", h.adapter_name);
        for width in [1024, 2048] {
            let source = sky(width);
            let levels = image_levels(source.height);

            // The first GPU run builds the pipelines: timed apart
            let started = std::time::Instant::now();
            prefilter_image(source.clone(), levels, Some(&gpu), NEVER);
            let first = started.elapsed();
            for round in 0..3 {
                let started = std::time::Instant::now();
                prefilter_image(source.clone(), levels, None, NEVER);
                let cpu = started.elapsed();
                let started = std::time::Instant::now();
                prefilter_image(source.clone(), levels, Some(&gpu), NEVER);
                let on_gpu = started.elapsed();
                println!(
                    "image filter width={width} levels={levels} round={round} cpu_ms={:.1} gpu_ms={:.1} first_gpu_ms={:.1}",
                    cpu.as_secs_f64() * 1000.0,
                    on_gpu.as_secs_f64() * 1000.0,
                    first.as_secs_f64() * 1000.0
                );
            }
        }
    }
}
