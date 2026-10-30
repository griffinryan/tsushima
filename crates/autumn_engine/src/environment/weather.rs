//! Coordinated, deterministic atmosphere and material state.
use crate::wind::{WindClock, WindSettings};
use bevy::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weather {
    Clear,
    Cloudy,
    Foggy,
    Rain,
}
impl Weather {
    pub const ALL: [Self; 4] = [Self::Clear, Self::Cloudy, Self::Foggy, Self::Rain];
    pub fn name(self) -> &'static str {
        match self {
            Self::Clear => "clear",
            Self::Cloudy => "cloudy",
            Self::Foggy => "foggy",
            Self::Rain => "rain",
        }
    }
    pub fn parse(s: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|w| w.name() == s)
            .unwrap_or_else(|| panic!("unknown weather: {s}"))
    }
    pub fn next(self) -> Self {
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
    }
    pub fn frame(self) -> Frame {
        let (cover, density, sun, fog, rain, wind) = match self {
            Self::Clear => (0.25, 0.55, 65000., 0.0011, 0., 5.5),
            Self::Cloudy => (0.64, 0.85, 42000., 0.0017, 0., 6.5),
            Self::Foggy => (0.76, 0.65, 16000., 0.006, 0., 2.5),
            Self::Rain => (0.90, 1.15, 28000., 0.0018, 0.55, 6.),
        };
        Frame {
            cover,
            density,
            sun,
            fog,
            rain,
            wind,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub cover: f32,
    pub density: f32,
    pub sun: f32,
    pub fog: f32,
    pub rain: f32,
    pub wind: f32,
}
impl Frame {
    fn mix(self, b: Self, t: f32) -> Self {
        let l = |a: f32, b: f32| a + (b - a) * t;
        Self {
            cover: l(self.cover, b.cover),
            density: l(self.density, b.density),
            sun: l(self.sun, b.sun),
            fog: l(self.fog, b.fog),
            rain: l(self.rain, b.rain),
            wind: l(self.wind, b.wind),
        }
    }
}
#[derive(Resource)]
pub struct WeatherState {
    pub target: Weather,
    pub frame: Frame,
    pub weights: [f32; 4],
    from_weights: [f32; 4],
    from: Frame,
    pub blend: f32,
    pub automatic: bool,
    hold: f32,
    pub seconds: f32,
    pub wetness: f32,
    pub wind_locked: bool,
    pub manual_wind: bool,
    pub quarter: bool,
    scheduled_target: Option<Weather>,
    scheduled_started: bool,
    scheduled_delay: f32,
}
impl WeatherState {
    pub fn schedule_transition(&mut self, target: Option<Weather>, delay: f32) {
        self.scheduled_target = target;
        self.scheduled_delay = delay;
        if target.is_some() {
            self.automatic = false;
        }
    }
    pub fn new(initial: Weather) -> Self {
        Self {
            target: initial,
            frame: initial.frame(),
            weights: std::array::from_fn(|i| if i == initial as usize { 1. } else { 0. }),
            from_weights: std::array::from_fn(|i| if i == initial as usize { 1. } else { 0. }),
            from: initial.frame(),
            blend: 5.,
            automatic: true,
            hold: 0.,
            seconds: 0.,
            wetness: if initial.frame().rain > 0. { 1. } else { 0. },
            wind_locked: false,
            manual_wind: false,
            quarter: false,
            scheduled_target: None,
            scheduled_started: false,
            scheduled_delay: 2.,
        }
    }
    pub fn select(&mut self, target: Weather) {
        self.from = self.frame;
        self.from_weights = self.weights;
        self.target = target;
        self.blend = 0.;
        self.hold = 0.;
        self.manual_wind = false;
    }
    pub fn benchmark_phase(&self) -> usize {
        if self.blend < 5. {
            1
        } else if self.scheduled_started {
            2
        } else {
            0
        }
    }
    pub fn tick(&mut self, dt: f32) {
        if dt <= 0. {
            return;
        }
        self.seconds += dt;
        if !self.scheduled_started
            && self.seconds >= self.scheduled_delay
            && let Some(target) = self.scheduled_target
        {
            self.select(target);
            self.scheduled_started = true;
        }
        if self.blend < 5. {
            self.blend = (self.blend + dt).min(5.);
            let t = self.blend / 5.;
            let smooth = t * t * (3. - 2. * t);
            self.weights = std::array::from_fn(|i| {
                let target = if i == self.target as usize { 1. } else { 0. };
                self.from_weights[i] + (target - self.from_weights[i]) * smooth
            });
            self.frame = self.from.mix(self.target.frame(), t * t * (3. - 2. * t));
        } else if self.automatic {
            self.hold += dt;
            if self.hold >= 120. {
                self.select(self.target.next());
            }
        }
        let wet = if self.frame.rain > 0.01 { 1. } else { 0. };
        let step = dt / if wet > self.wetness { 5. } else { 30. };
        self.wetness += (wet - self.wetness).clamp(-step, step);
    }
}
#[derive(Component)]
pub(crate) struct WeatherSun;
pub(crate) fn setup(mut commands: Commands, sun: Single<Entity, With<DirectionalLight>>) {
    commands.entity(*sun).insert(WeatherSun);
}

pub(crate) fn update(
    options: Res<crate::runtime::RuntimeSettings>,
    time: Res<Time>,
    visual: Option<Res<crate::runtime::DeterministicStep>>,
    clock: Res<WindClock>,
    mut state: ResMut<WeatherState>,
    mut wind: ResMut<WindSettings>,
) {
    let dt = crate::runtime::weather_delta(
        time.delta_secs(),
        visual.as_deref(),
        clock.paused,
        options.hold_environment,
    );
    state.tick(dt);
    let f = state.frame;
    if !state.wind_locked && !state.manual_wind {
        wind.speed = f.wind;
        wind.gust = 1.1;
        wind.turbulence = 0.35;
        wind.leaf_rate = 1.8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn supported_presets_parse_and_cycle() {
        let mut current = Weather::Clear;
        for name in ["clear", "cloudy", "foggy", "rain"] {
            assert_eq!(Weather::parse(name), current);
            current = current.next();
        }
        assert_eq!(current, Weather::Clear);
        assert!(std::panic::catch_unwind(|| Weather::parse("thunderstorm")).is_err());
    }
    #[test]
    fn blend_endpoints_and_interrupt() {
        let mut s = WeatherState::new(Weather::Clear);
        s.select(Weather::Rain);
        s.tick(2.5);
        assert!((s.frame.rain - 0.275).abs() < 1e-5);
        assert_eq!(s.weights, [0.5, 0., 0., 0.5]);
        let before_weights = s.weights;
        let before = s.frame.rain;
        s.select(Weather::Clear);
        assert_eq!(s.frame.rain, before);
        assert_eq!(s.weights, before_weights);
        s.tick(5.);
        assert_eq!(s.frame.rain, 0.);
        assert_eq!(s.blend, 5.);
        assert_eq!(s.weights, [1., 0., 0., 0.]);
    }
    #[test]
    fn hold_wrap_pause_and_dry() {
        let mut s = WeatherState::new(Weather::Rain);
        s.tick(120.);
        assert_eq!(s.target, Weather::Clear);
        s.tick(5.);
        s.automatic = false;
        s.tick(30.);
        assert_eq!(s.wetness, 0.);
        let t = s.seconds;
        s.tick(0.);
        assert_eq!(s.seconds, t);
        s.tick(200.);
        assert_eq!(s.target, Weather::Clear);
    }
    #[test]
    fn deterministic() {
        let mut a = WeatherState::new(Weather::Rain);
        let mut b = WeatherState::new(Weather::Rain);
        a.select(Weather::Foggy);
        b.select(Weather::Foggy);
        for _ in 0..1200 {
            a.tick(1. / 60.);
            b.tick(0.);
            b.tick(1. / 60.);
        }
        assert_eq!(a.frame.cover, b.frame.cover);
        assert_eq!(a.wetness, b.wetness);
    }
}
