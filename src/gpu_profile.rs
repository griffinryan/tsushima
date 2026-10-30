//! Optional pass-boundary timestamps: supported on Metal without encoder timestamps.
use bevy::{
    prelude::*,
    render::{
        Render, RenderApp, RenderStartup, RenderSystems,
        render_resource::*,
        renderer::{
            PendingCommandBuffers, RenderDevice, RenderGraph, RenderGraphSystems, RenderQueue,
        },
    },
};
use std::{
    collections::BTreeMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

pub struct GpuProfilePlugin;
impl Plugin for GpuProfilePlugin {
    fn build(&self, app: &mut App) {
        let enabled = std::env::args().any(|a| a == "--profile-gpu");
        if enabled {
            app.add_plugins((
                bevy::render::diagnostic::RenderDiagnosticsPlugin,
                bevy::diagnostic::LogDiagnosticsPlugin::default(),
            ));
        }
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            if enabled {
                render.init_resource::<CpuStages>().add_systems(
                    Render,
                    (
                        cpu_begin
                            .after(RenderSystems::ExtractCommands)
                            .before(RenderSystems::PrepareAssets),
                        cpu_prepared
                            .after(RenderSystems::Prepare)
                            .before(RenderSystems::Render),
                        cpu_rendered
                            .after(RenderSystems::Render)
                            .before(RenderSystems::Cleanup),
                    ),
                );
            }
            render
                .insert_resource(Enabled(enabled))
                .add_systems(RenderStartup, init)
                .add_systems(
                    RenderGraph,
                    resolve
                        .after(RenderGraphSystems::Render)
                        .before(RenderGraphSystems::Submit),
                );
        }
    }
}
#[derive(Resource)]
struct Enabled(bool);
#[derive(Resource, Default)]
pub struct GpuProfile {
    queries: Option<wgpu::QuerySet>,
    skipped: std::collections::HashSet<String>,
    labels: Mutex<Vec<&'static str>>,
    pending: Arc<AtomicUsize>,
    totals: Arc<Mutex<BTreeMap<&'static str, (usize, f64, f64)>>>,
}
fn init(mut commands: Commands, enabled: Res<Enabled>, device: Res<RenderDevice>) {
    let args: Vec<_> = std::env::args().collect();
    let skipped: std::collections::HashSet<String> = args
        .iter()
        .position(|a| a == "--benchmark-skip")
        .map_or_else(Default::default, |i| {
            assert!(
                args.iter().any(|a| a == "--benchmark"),
                "isolation is benchmark-only"
            );
            args.get(i + 1)
                .expect("missing isolation list")
                .split(',')
                .map(|s| {
                    assert!(
                        [
                            "haze",
                            "look",
                            "probes",
                            "clouds",
                            "environment",
                            "shadows",
                            "contact",
                            "grass",
                            "trees",
                            "terrain"
                        ]
                        .contains(&s),
                        "unknown isolation pass"
                    );
                    s.to_owned()
                })
                .collect()
        });
    if !skipped.is_empty() {
        warn!("BENCHMARK diagnostic isolation={skipped:?}; not an acceptance run");
    }
    let supported = device.features().contains(WgpuFeatures::TIMESTAMP_QUERY);
    if enabled.0 {
        info!("GPU_PROFILE pass_boundary_timestamps={supported}");
    }
    commands.insert_resource(GpuProfile {
        skipped,
        queries: (enabled.0 && supported).then(|| {
            device
                .wgpu_device()
                .create_query_set(&wgpu::QuerySetDescriptor {
                    label: Some("performance timestamps"),
                    ty: wgpu::QueryType::Timestamp,
                    count: 128,
                })
        }),
        ..default()
    });
}
impl GpuProfile {
    pub fn skip(&self, label: &str) -> bool {
        self.skipped.contains(label)
    }
    fn indices(&self, label: &'static str) -> Option<(&wgpu::QuerySet, u32)> {
        let queries = self.queries.as_ref()?;
        if self.pending.load(Ordering::Relaxed) >= 3 {
            return None;
        }
        let mut labels = self.labels.lock().unwrap();
        if labels.len() >= 64 {
            return None;
        }
        let index = labels.len() as u32 * 2;
        labels.push(label);
        Some((queries, index))
    }
    pub fn compute(&self, label: &'static str) -> Option<wgpu::ComputePassTimestampWrites<'_>> {
        let (query_set, i) = self.indices(label)?;
        Some(wgpu::ComputePassTimestampWrites {
            query_set,
            beginning_of_pass_write_index: Some(i),
            end_of_pass_write_index: Some(i + 1),
        })
    }
    pub fn render(&self, label: &'static str) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        let (query_set, i) = self.indices(label)?;
        Some(wgpu::RenderPassTimestampWrites {
            query_set,
            beginning_of_pass_write_index: Some(i),
            end_of_pass_write_index: Some(i + 1),
        })
    }
}
fn resolve(
    profile: Res<GpuProfile>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    mut pending: ResMut<PendingCommandBuffers>,
) {
    let labels = std::mem::take(&mut *profile.labels.lock().unwrap());
    if labels.is_empty() {
        return;
    }
    let size = labels.len() as u64 * 16;
    let resolve = device.create_buffer(&BufferDescriptor {
        label: Some("timestamp resolve"),
        size,
        usage: BufferUsages::QUERY_RESOLVE | BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    let readback = device.create_buffer(&BufferDescriptor {
        label: Some("timestamp readback"),
        size,
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&default());
    encoder.resolve_query_set(
        profile.queries.as_ref().unwrap(),
        0..labels.len() as u32 * 2,
        &resolve,
        0,
    );
    encoder.copy_buffer_to_buffer(&resolve, 0, &readback, 0, size);
    let buffer = readback.clone();
    let period = queue.get_timestamp_period() as f64 / 1_000_000.;
    let count = profile.pending.clone();
    count.fetch_add(1, Ordering::Relaxed);
    let totals = profile.totals.clone();
    encoder.map_buffer_on_submit(&readback, MapMode::Read, .., move |result| {
        if result.is_ok() {
            let data = buffer.slice(..).get_mapped_range();
            let mut totals = totals.lock().unwrap();
            for (label, bytes) in labels.into_iter().zip(data.as_chunks::<16>().0.iter()) {
                let begin = u64::from_le_bytes(bytes[..8].try_into().unwrap());
                let end = u64::from_le_bytes(bytes[8..].try_into().unwrap());
                let ms = end.saturating_sub(begin) as f64 * period;
                let total = totals.entry(label).or_default();
                total.0 += 1;
                total.1 += ms;
                total.2 = total.2.max(ms);
                if total.0.is_multiple_of(120) {
                    info!(
                        "GPU_PROFILE pass={label} samples={} mean_ms={:.3} max_ms={:.3}",
                        total.0,
                        total.1 / total.0 as f64,
                        total.2
                    );
                }
            }
            drop(data);
            buffer.unmap();
        } else {
            warn!("GPU_PROFILE timestamp readback failed");
        }
        count.fetch_sub(1, Ordering::Relaxed);
    });
    pending.push_encoder(encoder);
}

#[derive(Resource)]
struct CpuStages {
    start: std::time::Instant,
    prepare_ms: f64,
    submit_ms: f64,
    frames: u32,
}
impl Default for CpuStages {
    fn default() -> Self {
        Self {
            start: std::time::Instant::now(),
            prepare_ms: 0.,
            submit_ms: 0.,
            frames: 0,
        }
    }
}
fn cpu_begin(mut stats: ResMut<CpuStages>) {
    stats.start = std::time::Instant::now();
}
fn cpu_prepared(mut stats: ResMut<CpuStages>) {
    stats.prepare_ms += stats.start.elapsed().as_secs_f64() * 1000.;
    stats.start = std::time::Instant::now();
}
fn cpu_rendered(mut stats: ResMut<CpuStages>) {
    stats.submit_ms += stats.start.elapsed().as_secs_f64() * 1000.;
    stats.frames += 1;
    if stats.frames.is_multiple_of(120) {
        info!(
            "CPU_PROFILE frames={} prepare_mean_ms={:.3} render_submit_mean_ms={:.3}",
            stats.frames,
            stats.prepare_ms / f64::from(stats.frames),
            stats.submit_ms / f64::from(stats.frames)
        );
    }
}
