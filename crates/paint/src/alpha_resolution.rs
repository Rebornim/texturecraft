//! The side, in texels, a brush alpha is rendered at before it is stamped

use crate::alphas::BASE;

/// Tip side for brush radius `size` (fraction of the mesh diagonal) on a `set`: stamp diameter as a power of two, in `BASE..=max_side`
pub fn library_tip_side(size: f32, set: (u32, u32), max_side: u32) -> u32 {
    let diameter = (2.0 * size.max(0.0) * set.0.max(set.1) as f32).ceil().min(u32::MAX as f32) as u32;
    diameter.max(BASE as u32).checked_next_power_of_two().unwrap_or(u32::MAX).min(max_side.max(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tip_side_keeps_the_cpu_side_and_the_device_bound() {
        assert_eq!(library_tip_side(0.05, (2048, 2048), u32::MAX), 512, "a small brush keeps the CPU image's side");
        assert_eq!(library_tip_side(0.5, (8192, 4096), 4096), 4096, "the device's texture side bounds the tip");
    }
}
