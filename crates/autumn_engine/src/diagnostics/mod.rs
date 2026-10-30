pub(crate) mod gpu_profile;

use bevy::prelude::*;
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU32, Ordering},
};

/// GPU parity outcomes. Only the engine's readback observers can mark success.
#[derive(Resource, Default)]
pub struct ParityStatus {
    pub(crate) gpu_verified: bool,
    pub(crate) cloud_verified: bool,
}
impl ParityStatus {
    pub fn gpu_verified(&self) -> bool {
        self.gpu_verified
    }
    pub fn cloud_verified(&self) -> bool {
        self.cloud_verified
    }
}

/// Live render-thread readiness without exposing mutable buffers or textures.
#[derive(Resource, Clone)]
pub struct RenderStatus {
    pipelines: Arc<AtomicBool>,
    haze: Arc<AtomicBool>,
    look: Arc<AtomicBool>,
    probes: Arc<AtomicU32>,
    uploads: Arc<crate::probe_upload::ProbeUploads>,
}
impl RenderStatus {
    pub(crate) fn from_gpu(gpu: &crate::weather_render::WeatherGpu) -> Self {
        Self {
            pipelines: gpu.pipelines_ready.clone(),
            haze: gpu.haze_ready.clone(),
            look: gpu.look_ready.clone(),
            probes: gpu.probes_ready.clone(),
            uploads: gpu.uploads.clone(),
        }
    }
    pub fn pipelines_ready(&self) -> bool {
        self.pipelines.load(Ordering::Acquire)
    }
    pub fn haze_ready(&self) -> bool {
        self.haze.load(Ordering::Acquire)
    }
    pub fn look_ready(&self) -> bool {
        self.look.load(Ordering::Acquire)
    }
    pub fn probe_generation(&self) -> u32 {
        self.probes.load(Ordering::Acquire)
    }
    pub fn uploaded_bytes(&self) -> u64 {
        self.uploads.bytes.load(Ordering::Relaxed)
    }
}

pub struct DiagnosticsPlugin;
impl Plugin for DiagnosticsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(gpu_profile::GpuProfilePlugin);
    }
}
