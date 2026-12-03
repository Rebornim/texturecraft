//! Built-in environments shipped as image files in the install's starter folder, not drawn in code

use crate::starter_key_light::StarterKeyLight;

/// A built-in environment read from an image file in the starter folder
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StarterEnvironment {
    /// The name shown and saved in `display.environment` (the source's own title, a proper name)
    pub name: &'static str,
    /// The file in the starter folder's `environments` directory
    pub file_name: &'static str,
    /// Exposure the loader applies to the texels once, in stops, so every map sits near the same brightness
    pub exposure_ev: f32,
    /// The drawn environment shown while the file is missing or unreadable
    pub fallback: &'static str,
    /// Where its shadow-casting light comes from
    pub key_light: StarterKeyLight,
}

/// Studio Small 03 is about 1.4 stops brighter on average than the other maps
const STUDIO_SMALL_03_EXPOSURE_EV: f32 = -1.3;

/// Starter environments, in menu order (after the drawn ones)
pub const STARTER_ENVIRONMENTS: [StarterEnvironment; 10] = [
    StarterEnvironment {
        name: "Studio Small 08",
        file_name: "studio_small_08_2k.hdr",
        exposure_ev: 0.0,
        fallback: "Studio Soft",
        key_light: StarterKeyLight::FromImage,
    },
    StarterEnvironment {
        name: "Studio Small 03",
        file_name: "studio_small_03_2k.hdr",
        exposure_ev: STUDIO_SMALL_03_EXPOSURE_EV,
        fallback: "Studio Contrast",
        key_light: StarterKeyLight::FromImage,
    },
    StarterEnvironment {
        name: "Hangar Interior",
        file_name: "hangar_interior_2k.hdr",
        exposure_ev: 0.0,
        fallback: "Warehouse",
        key_light: StarterKeyLight::FromImage,
    },
    StarterEnvironment {
        name: "Industrial Pipe & Valve 01",
        file_name: "industrial_pipe_and_valve_01_2k.hdr",
        exposure_ev: 0.0,
        fallback: "Warehouse",
        key_light: StarterKeyLight::FromImage,
    },
    StarterEnvironment {
        name: "Skylit Garage",
        file_name: "skylit_garage_2k.hdr",
        exposure_ev: 0.0,
        fallback: "Warehouse",
        key_light: StarterKeyLight::FromImage,
    },
    StarterEnvironment {
        name: "Qwantani Patio",
        file_name: "qwantani_patio_2k.hdr",
        exposure_ev: 0.0,
        fallback: "Overcast",
        key_light: StarterKeyLight::FromImage,
    },
    StarterEnvironment {
        name: "Kloofendal 48d Partly Cloudy (Pure Sky)",
        file_name: "kloofendal_48d_partly_cloudy_puresky_2k.hdr",
        exposure_ev: 0.0,
        fallback: "Overcast",
        key_light: StarterKeyLight::FromImage,
    },
    StarterEnvironment {
        name: "Overcast Soil (Pure Sky)",
        file_name: "overcast_soil_puresky_2k.hdr",
        exposure_ev: 0.0,
        fallback: "Overcast",
        key_light: StarterKeyLight::FromImage,
    },
    StarterEnvironment {
        name: "Venice Sunset",
        file_name: "venice_sunset_2k.hdr",
        exposure_ev: 0.0,
        fallback: "Sunset",
        key_light: StarterKeyLight::FromImage,
    },
    StarterEnvironment { name: "Satara Night", file_name: "satara_night_2k.hdr", exposure_ev: 0.0, fallback: "Night", key_light: StarterKeyLight::FromImage },
];

impl StarterEnvironment {
    /// The starter environment called `name`, if it is one
    pub fn find(name: &str) -> Option<&'static StarterEnvironment> {
        STARTER_ENVIRONMENTS.iter().find(|entry| entry.name == name)
    }

    /// The drawn environment that stands for `name`: a starter environment's fallback, any other name as it is
    pub fn drawn_name(name: &str) -> &str {
        Self::find(name).map_or(name, |entry| entry.fallback)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::ENVIRONMENTS;

    /// A starter environment without its file is drawn as a built-in one, never as an unknown name
    #[test]
    fn every_starter_environment_falls_back_to_a_drawn_one() {
        for entry in STARTER_ENVIRONMENTS {
            assert!(ENVIRONMENTS.contains(&StarterEnvironment::drawn_name(entry.name)), "{}", entry.name);
            assert!(!ENVIRONMENTS.contains(&entry.name), "{} shadows a drawn environment", entry.name);
        }
        assert_eq!(StarterEnvironment::drawn_name("Night"), "Night");
    }
}
