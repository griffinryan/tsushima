//! Explicit, reproducible environment budgets. Cinematic retains the original settings.
use bevy::{prelude::*, render::extract_resource::ExtractResource};

#[derive(Resource, Clone, Debug, ExtractResource)]
pub struct QualitySettings {
    pub name: &'static str,
    pub grass_counts: [usize; 3],
    pub grass_segments: [u32; 3],
    pub grass_range: [f32; 2],
    pub haze: UVec3,
    pub shadow_distance: f32,
    pub contact_steps: u32,
    pub cloud_quarter: bool,
    pub upload_bytes: usize,
    pub stream_ms: f32,
}
impl Default for QualitySettings {
    fn default() -> Self {
        Self::preset("cinematic")
    }
}
impl QualitySettings {
    pub fn preset(name: &str) -> Self {
        let balanced = match name {
            "balanced" => true,
            "cinematic" => false,
            _ => panic!("quality must be balanced or cinematic"),
        };
        Self {
            name: if balanced { "balanced" } else { "cinematic" },
            grass_counts: if balanced {
                [8192, 1024, 512]
            } else {
                [8192, 2048, 512]
            },
            grass_segments: if balanced { [4, 2, 1] } else { [4, 3, 2] },
            grass_range: if balanced { [95., 112.] } else { [135., 160.] },
            haze: if balanced {
                UVec3::new(96, 48, 64)
            } else {
                UVec3::new(128, 64, 64)
            },
            shadow_distance: if balanced { 240. } else { 320. },
            contact_steps: if balanced { 4 } else { 8 },
            cloud_quarter: balanced,
            upload_bytes: 512 * 1024,
            stream_ms: 1.0,
        }
    }
    pub fn parse(args: &[String]) -> Self {
        Self::preset(
            args.iter()
                .position(|s| s == "--quality")
                .map_or("balanced", |i| {
                    args.get(i + 1).expect("missing quality preset")
                }),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn presets_preserve_foreground_and_uniform_lod_prefixes() {
        for name in ["balanced", "cinematic"] {
            let q = QualitySettings::preset(name);
            assert_eq!(q.grass_counts[0], 8192);
            assert!(q.grass_counts.windows(2).all(|n| n[0] >= n[1]));
            assert!(q.grass_counts.iter().all(|n| n % 512 == 0));
            assert!(q.grass_range[0] >= crate::foliage::GRASS_FADES[3]);
            assert!(q.grass_range[1] > q.grass_range[0]);
        }
    }
}
