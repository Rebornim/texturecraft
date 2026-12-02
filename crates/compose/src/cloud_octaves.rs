use texturecraft_geom::glam::Vec2;
use texturecraft_texel::noise;

/// How a Clouds look (or Fine noise, one octave) sums octaves of tiling gradient noise and maps the sum to its tone
#[derive(Debug)]
pub struct CloudOctaves {
    /// Cycles per repeat of the first octave; each next octave doubles it
    pub base_frequency: u32,
    pub octaves: u32,
    /// Each octave's strength relative to the one before
    pub persistence: f32,
    /// The power the sum is raised to: below 1 opens dark troughs, above 1 leaves bright flecks on a dark ground
    pub gamma: f32,
    /// The raised sum's mean and standard deviation over many seeds, so the tone lands where it should
    pub raised_mean: f32,
    pub raised_spread: f32,
    /// The look's mean tone and standard deviation
    pub mean: f32,
    pub spread: f32,
}

impl CloudOctaves {
    /// The look at `point` (in repeats), meeting itself every `period` repeats when given
    pub(crate) fn value(&self, point: Vec2, seed: u32, period: Option<u32>) -> f32 {
        // Each octave gets its own seed so their lattices don't line up
        const OCTAVE_SEED_STRIDE: u32 = 31;

        let (mut sum, mut amplitude, mut total, mut frequency) = (0.0, 1.0, 0.0, self.base_frequency);
        for octave in 0..self.octaves {
            let lattice_period = period.map(|repeats| repeats.saturating_mul(frequency));
            let octave_seed = seed.wrapping_add(octave.wrapping_mul(OCTAVE_SEED_STRIDE));
            sum += amplitude * noise::tiled_gradient((point * frequency as f32).to_array(), lattice_period, octave_seed);
            total += amplitude;
            amplitude *= self.persistence;
            frequency = frequency.saturating_mul(2);
        }

        let raised = (sum / total).powf(self.gamma);
        (self.mean + (raised - self.raised_mean) / self.raised_spread * self.spread).clamp(0.0, 1.0)
    }
}
