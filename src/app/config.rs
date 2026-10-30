//! CLI translation lives in the application, never in the engine.
use crate::devtools::lighting_panel::AuthoringUi;
use autumn_engine::environment::{
    lighting::Lighting,
    lighting_profile::{Authoring, LightingProfile},
    look::LookSettings,
    weather::{Weather, WeatherState},
};
use bevy::prelude::*;
pub fn weather(args: &[String]) -> WeatherState {
    let value = |key: &str| {
        args.iter()
            .position(|a| a == key)
            .map(|i| args.get(i + 1).unwrap_or_else(|| panic!("missing {key}")))
    };
    let initial = value("--weather").map_or(Weather::Clear, |s| Weather::parse(s));
    let capture = args.iter().any(|a| a == "--visual-test");
    let mut state = WeatherState::new(initial);
    state.automatic = (!capture || args.iter().any(|a| a == "--weather-cycle"))
        && !args.iter().any(|a| a == "--weather-hold");
    state.wind_locked = value("--wind-preset").is_some();
    state.quarter = match value("--cloud-quality")
        .map(String::as_str)
        .unwrap_or("half")
    {
        "half" => false,
        "quarter" => true,
        _ => panic!("cloud quality must be half or quarter"),
    };
    state.schedule_transition(
        value("--weather-transition-to").map(|s| Weather::parse(s)),
        if args.iter().any(|a| a == "--benchmark") {
            5.
        } else {
            2.
        },
    );
    state
}
pub fn look(args: &[String]) -> LookSettings {
    let mut s = LookSettings::default();
    if let Some(i) = args.iter().position(|x| x == "--look") {
        s.ethereal = match args.get(i + 1).map(String::as_str) {
            Some("ethereal") => true,
            Some("baseline") => false,
            _ => panic!("--look expects baseline or ethereal"),
        };
    }
    if let Some(i) = args.iter().position(|x| x == "--exposure-ev100") {
        let ev: f32 = args
            .get(i + 1)
            .expect("missing EV100")
            .parse()
            .expect("invalid EV100");
        assert!(ev.is_finite() && (-10. ..=25.).contains(&ev));
        s.fixed_ev = Some(ev);
    }
    s
}
pub fn lighting(args: &[String]) -> Lighting {
    let mut s = Lighting::default();
    let value = |key| {
        args.iter().position(|a| a == key).map(|i| {
            args.get(i + 1)
                .expect("missing lighting argument")
                .parse::<f32>()
                .expect("invalid lighting number")
        })
    };
    if let Some(h) = value("--time-of-day") {
        assert!(h.is_finite() && (0. ..24.).contains(&h));
        s.hour = h;
    }
    if let Some(d) = value("--day-length") {
        assert!(d.is_finite() && d >= 24.);
        s.day_length = d;
    }
    s.held = args.iter().any(|a| a == "--time-hold")
        || (args.iter().any(|a| a == "--visual-test") && !args.iter().any(|a| a == "--time-cycle"));
    let preset = args
        .iter()
        .position(|a| a == "--weather")
        .map_or(crate::weather::Weather::Clear, |i| {
            crate::weather::Weather::parse(args.get(i + 1).expect("missing weather"))
        });
    s.evaluate(preset.frame().sun);
    let mut look = look(args);
    look.evaluate(s.hour);
    s.ev100 = look
        .fixed_ev
        .unwrap_or(s.target_exposure() - look.compensation);
    s
}
pub fn lighting_profile(args: &[String]) -> (Authoring, AuthoringUi) {
    let mut panel = AuthoringUi {
        visible: args.iter().any(|a| a == "--lighting-panel"),
        ..default()
    };
    let mut a = Authoring::default();
    if let Some(i) = args.iter().position(|x| x == "--lighting-profile") {
        panel.path = args
            .get(i + 1)
            .expect("--lighting-profile requires a path")
            .into();
        match LightingProfile::load(&panel.path) {
            Ok(p) => a.profile = p,
            Err(e) => {
                eprintln!("Lighting profile rejected: {e}; retaining defaults");
                panel.status = e;
            }
        }
    }
    (a, panel)
}
#[cfg(test)]
mod exposure_tests {
    use super::*;
    #[test]
    fn fixed_exposure_overrides_day_and_weather_calibration() {
        for hour in ["0", "6", "12", "18"] {
            let args = [
                "--look",
                "ethereal",
                "--time-of-day",
                hour,
                "--weather",
                "rain",
                "--exposure-ev100",
                "8.25",
            ]
            .map(str::to_owned);
            assert_eq!(lighting(&args).ev100, 8.25);
        }
    }
}

#[derive(Resource, Default)]
pub struct RunOptions {
    pub initial_view: usize,
    pub smoke: bool,
    pub benchmark: bool,
    pub benchmark_seconds: f32,
    pub benchmark_stationary: bool,
    pub benchmark_path: bool,
    pub benchmark_output: Option<std::path::PathBuf>,
    pub capture: bool,
}

pub fn runtime_settings(args: &[String]) -> autumn_engine::runtime::RuntimeSettings {
    let skip = args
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
    autumn_engine::runtime::RuntimeSettings {
        skip,
        profile_gpu: args.iter().any(|a| a == "--profile-gpu"),
        hold_environment: false,
    }
}

#[cfg(test)]
mod configuration_tests {
    use super::*;
    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|v| (*v).to_owned()).collect()
    }

    #[test]
    fn capture_defaults_hold_weather_and_time_but_allow_explicit_cycles() {
        let capture = args(&["--visual-test"]);
        assert!(!weather(&capture).automatic);
        assert!(lighting(&capture).held);
        let cycling = args(&["--visual-test", "--weather-cycle", "--time-cycle"]);
        assert!(weather(&cycling).automatic);
        assert!(!lighting(&cycling).held);
    }

    #[test]
    fn scheduled_weather_keeps_benchmark_delay_and_wind_override() {
        let mut state = weather(&args(&[
            "--benchmark",
            "--weather-transition-to",
            "rain",
            "--wind-preset",
            "calm",
            "--cloud-quality",
            "quarter",
        ]));
        assert!(state.wind_locked && state.quarter && !state.automatic);
        state.tick(4.9);
        assert_eq!(state.target, Weather::Clear);
        state.tick(0.2);
        assert_eq!(state.target, Weather::Rain);
        let mut live = weather(&args(&["--weather-transition-to", "rain"]));
        live.tick(2.);
        assert_eq!(live.target, Weather::Rain);
    }

    #[test]
    fn isolation_is_explicit_and_validated_before_engine_creation() {
        let settings = runtime_settings(&args(&[
            "--benchmark",
            "--benchmark-skip",
            "probes,grass",
            "--profile-gpu",
        ]));
        assert!(
            settings.profile_gpu
                && settings.skip.contains("grass")
                && settings.skip.contains("probes")
        );
        assert!(
            std::panic::catch_unwind(|| runtime_settings(&args(&["--benchmark-skip", "grass"])))
                .is_err()
        );
        assert!(
            std::panic::catch_unwind(|| runtime_settings(&args(&[
                "--benchmark",
                "--benchmark-skip",
                "unknown"
            ])))
            .is_err()
        );
    }
}
