//! Host contracts: one primary view, explicit timing, and ordered extension points.
use bevy::prelude::*;
use std::collections::HashSet;

/// Attach to exactly one camera before `StartupSet::WeatherRender`.
#[derive(Component)]
pub struct PrimaryView;

/// Host-selected runtime behavior. Isolation is diagnostic, never an acceptance run.
#[derive(Resource, Clone, Default)]
pub struct RuntimeSettings {
    pub profile_gpu: bool,
    pub skip: HashSet<String>,
    /// Hold weather and celestial progression during benchmark warm-up; wind still runs.
    pub hold_environment: bool,
}

/// Optional fixed simulation input. Absence means normal wall-clock stepping.
#[derive(Resource, Clone, Copy)]
pub struct DeterministicStep {
    pub dt: f32,
    /// Probe residency fades advance during capture preparation, even at dt=0.
    pub started: bool,
}

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StartupSet {
    Wind,
    Scene,
    WeatherRender,
    Weather,
    Vegetation,
    World,
    Rain,
    Leaves,
}

/// Ordered extension points preserve the original demo's frame semantics.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EngineSet {
    Input,
    Automation,
    Capture,
    Timing,
    WeatherInput,
    Weather,
    LightingInput,
    Lighting,
    Wind,
    RenderUpload,
    Emitters,
    Streaming,
    Isolation,
    Overlay,
}

/// Schedule and host resource defaults, also usable by headless test applications.
pub struct RuntimePlugin;
impl Plugin for RuntimePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<RuntimeSettings>()
            .init_resource::<crate::diagnostics::ParityStatus>()
            .init_resource::<crate::wind::WindSettings>()
            .init_resource::<crate::wind::WindClock>()
            .init_resource::<crate::lighting::Lighting>()
            .init_resource::<crate::look::LookSettings>()
            .init_resource::<crate::lighting_profile::Authoring>()
            .init_resource::<crate::world::streaming::Streaming>();
        if !app
            .world()
            .contains_resource::<crate::weather::WeatherState>()
        {
            app.insert_resource(crate::weather::WeatherState::new(
                crate::weather::Weather::Clear,
            ));
        }
        app.configure_sets(
            Startup,
            (
                StartupSet::Wind,
                StartupSet::Scene,
                StartupSet::WeatherRender,
                StartupSet::Weather,
                StartupSet::Vegetation,
                StartupSet::World,
                StartupSet::Rain,
                StartupSet::Leaves,
            )
                .chain(),
        );
        app.configure_sets(
            Update,
            (
                EngineSet::Input,
                EngineSet::Automation,
                EngineSet::Capture,
                EngineSet::Timing,
                EngineSet::WeatherInput,
                EngineSet::Weather,
                EngineSet::LightingInput,
                EngineSet::Lighting,
                EngineSet::Wind,
                EngineSet::RenderUpload,
                EngineSet::Emitters,
                EngineSet::Streaming,
                EngineSet::Isolation,
                EngineSet::Overlay,
            )
                .chain(),
        );
    }
}

/// Add after Bevy's DefaultPlugins. The host supplies a camera, light, and asset root.
pub struct AutumnEnginePlugin;
impl Plugin for AutumnEnginePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            RuntimePlugin,
            crate::diagnostics::DiagnosticsPlugin,
            crate::environment::EnvironmentPlugin,
            crate::render::LandscapeRenderPlugin,
            crate::world::LandscapeWorldPlugin,
        ));
    }
}

pub(crate) fn frame_delta(wall: f32, step: Option<&DeterministicStep>) -> f32 {
    step.map_or(wall.min(0.1), |s| s.dt)
}
pub(crate) fn wind_delta(wall: f32, step: Option<&DeterministicStep>, paused: bool) -> f32 {
    step.map_or_else(|| if paused { 0. } else { wall.min(0.1) }, |s| s.dt)
}
pub(crate) fn weather_delta(
    wall: f32,
    step: Option<&DeterministicStep>,
    paused: bool,
    hold: bool,
) -> f32 {
    wind_delta(wall, step, paused || hold)
}
pub(crate) fn probe_delta(wall: f32, step: Option<&DeterministicStep>) -> f32 {
    step.map_or(wall.min(0.1), |s| if s.started { s.dt } else { 1. / 60. })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        weather::{Weather, WeatherState},
        wind::{WindClock, WindSettings},
    };

    #[test]
    fn headless_environment_holds_weather_but_not_wind_during_warmup() {
        let mut time = Time::<()>::default();
        time.advance_by(std::time::Duration::from_secs_f32(0.05));
        let mut app = App::new();
        app.insert_resource(RuntimeSettings {
            hold_environment: true,
            ..default()
        })
        .insert_resource(time)
        .add_plugins(RuntimePlugin)
        .add_systems(Update, crate::weather::update.in_set(EngineSet::Weather))
        .add_systems(Update, crate::wind::update.in_set(EngineSet::Wind));
        app.update();
        assert_eq!(app.world().resource::<WeatherState>().seconds, 0.);
        assert!((app.world().resource::<WindClock>().seconds - 0.05).abs() < 1e-6);
        app.world_mut()
            .resource_mut::<RuntimeSettings>()
            .hold_environment = false;
        app.update();
        assert!((app.world().resource::<WeatherState>().seconds - 0.05).abs() < 1e-6);
        app.world_mut().resource_mut::<WindClock>().paused = true;
        let before = app.world().resource::<WindClock>().seconds;
        app.update();
        assert_eq!(app.world().resource::<WindClock>().seconds, before);
        assert_eq!(
            app.world().resource::<WindSettings>().speed,
            Weather::Clear.frame().wind
        );
    }

    #[test]
    fn capture_waiting_and_probe_preparation_keep_distinct_clock_semantics() {
        let preparing = DeterministicStep {
            dt: 0.,
            started: false,
        };
        assert_eq!(wind_delta(0.2, Some(&preparing), false), 0.);
        assert_eq!(weather_delta(0.2, Some(&preparing), false, false), 0.);
        assert_eq!(probe_delta(0.2, Some(&preparing)), 1. / 60.);
        let waiting = DeterministicStep {
            started: true,
            ..preparing
        };
        assert_eq!(probe_delta(0.2, Some(&waiting)), 0.);
        let advancing = DeterministicStep {
            dt: 1. / 60.,
            started: true,
        };
        assert_eq!(
            weather_delta(0.2, Some(&advancing), true, true),
            advancing.dt
        );
        assert_eq!(frame_delta(0.2, None), 0.1);
        assert_eq!(probe_delta(0.2, None), 0.1);
    }

    #[derive(Resource)]
    struct Fence;
    #[derive(Resource, Default)]
    struct Order(Vec<u8>);
    #[test]
    fn host_sets_flush_commands_and_run_before_engine_consumers() {
        let mut app = App::new();
        app.add_plugins(RuntimePlugin)
            .init_resource::<Order>()
            .add_systems(
                Startup,
                (|mut commands: Commands| {
                    commands.insert_resource(Fence);
                })
                .in_set(StartupSet::Scene),
            )
            .add_systems(
                Startup,
                (|_: Res<Fence>, mut order: ResMut<Order>| {
                    order.0.push(0);
                })
                .in_set(StartupSet::WeatherRender),
            )
            .add_systems(
                Update,
                (|mut commands: Commands, mut order: ResMut<Order>| {
                    order.0.push(1);
                    commands.insert_resource(DeterministicStep {
                        dt: 0.,
                        started: false,
                    });
                })
                .in_set(EngineSet::Timing),
            )
            .add_systems(
                Update,
                (|step: Res<DeterministicStep>, mut order: ResMut<Order>| {
                    assert_eq!(step.dt, 0.);
                    order.0.push(2);
                })
                .in_set(EngineSet::Weather),
            );
        app.update();
        assert_eq!(app.world().resource::<Order>().0, [0, 1, 2]);
    }
}
