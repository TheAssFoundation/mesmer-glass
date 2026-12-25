// SPDX-License-Identifier: MIT

//! COSMIC's own glass settings: frost thickness and glass opacity. These are the same two values as the
//! sliders of Settings > Appearance, kept in the COSMIC theme, so the applet and Settings always agree:
//! there is no second copy to drift apart.

use cosmic::cosmic_config::{Config, ConfigSet, CosmicConfigEntry};
use cosmic::cosmic_theme::{AlphaMap, BlurStrength, Theme, ThemeBuilder};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// Highest frost level (COSMIC has 14 levels, 0..=13).
pub const FROST_MAX: u8 = 13;

/// After the last slider movement the themes are rebuilt once (window and panel colours depend on both values).
const REBUILD_AFTER: Duration = Duration::from_millis(180);
static GENERATION: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glass {
    /// Frost thickness, 0..=13.
    pub frost: u8,
    /// Glass opacity, 0.0 (clear) ..= 1.0 (solid); 0.5 is COSMIC's default.
    pub opacity: f32,
}

impl Glass {
    pub fn of(theme: &Theme) -> Self {
        Self { frost: (theme.frosted as u8).min(FROST_MAX), opacity: theme.alpha_map.guess_offset().clamp(0.0, 1.0) }
    }

    /// What the system uses now (the dark and light themes are kept the same, so either will do).
    pub fn read() -> Self {
        let theme = Theme::dark_config().ok().map(|config| match Theme::get_entry(&config) {
            Ok(theme) | Err((_, theme)) => theme,
        });
        theme.as_ref().map_or(Self { frost: BlurStrength::default() as u8, opacity: 0.5 }, Self::of)
    }

    /// The frost as the preview's 0..1 value.
    pub fn frost_unit(self) -> f32 {
        f32::from(self.frost) / f32::from(FROST_MAX)
    }
}

impl Glass {
    /// The slider position after `notches` of the wheel, one level each. Frost has 14 levels, so parts of a notch
    /// (fine wheels, trackpads) are kept in `rest` until they make a whole one: by themselves they would round away.
    pub fn frost_after(self, notches: f32, rest: &mut f32) -> f32 {
        if notches * *rest < 0.0 {
            *rest = 0.0;
        }
        *rest += notches;
        let levels = (*rest + 0.001 * notches.signum()).trunc();
        *rest -= levels;
        let frost = (f32::from(self.frost) + levels).clamp(0.0, f32::from(FROST_MAX)) as u8;
        Glass { frost, ..self }.frost_unit()
    }
}

/// Whether this wheel event is the one before it again. In an applet every one comes twice, within a millisecond:
/// winit and libcosmic's own Wayland code each have a `wl_pointer` and both report it.
pub fn is_twin(notches: f32, now: Instant, last: &mut Option<(f32, Instant)>) -> bool {
    let twin = last.is_some_and(|(n, at)| n == notches && now.duration_since(at) < Duration::from_millis(5));
    *last = (!twin).then_some((notches, now));
    twin
}

/// Slider position 0..1 to a frost level.
pub fn frost_level(unit: f32) -> u8 {
    (unit.clamp(0.0, 1.0) * f32::from(FROST_MAX)).round() as u8
}

/// The alpha map of a glass opacity, by the rule Settings uses.
pub fn alpha_map(opacity: f32) -> AlphaMap {
    let opacity = opacity.clamp(0.0, 1.0);
    let map = AlphaMap::default();
    let span = if opacity < 0.5 { map.extremely_high_2 } else { 1.0 - map.extremely_low };
    map.offset((opacity - 0.5) / 0.5 * span)
}

fn pairs() -> Vec<(Config, Config)> {
    let pair = |builder: Result<Config, _>, theme: Result<Config, _>| Some((builder.ok()?, theme.ok()?));
    [
        pair(ThemeBuilder::dark_config(), Theme::dark_config()),
        pair(ThemeBuilder::light_config(), Theme::light_config()),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn set(key: &str, write: impl Fn(&Config) -> Result<(), cosmic::cosmic_config::Error>) {
    for (builder, theme) in pairs() {
        for config in [&builder, &theme] {
            if let Err(why) = write(config) {
                tracing::warn!("system glass setting {key} not saved: {why}");
            }
        }
    }
    rebuild_later();
}

pub fn set_frost(level: u8) {
    if let Ok(strength) = BlurStrength::try_from(level.min(FROST_MAX)) {
        set("frosted", |config| config.set("frosted", strength));
    }
}

pub fn set_opacity(opacity: f32) {
    let map = alpha_map(opacity);
    set("alpha_map", |config| config.set("alpha_map", map));
}

/// Rebuild the dark and light themes from their builders once the slider has rested.
fn rebuild_later() {
    let mine = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    std::thread::spawn(move || {
        std::thread::sleep(REBUILD_AFTER);
        if GENERATION.load(Ordering::SeqCst) != mine {
            return;
        }
        for (builder_config, theme_config) in pairs() {
            let builder = match ThemeBuilder::get_entry(&builder_config) {
                Ok(builder) | Err((_, builder)) => builder,
            };
            if let Err(why) = builder.build().write_entry(&theme_config) {
                tracing::warn!("theme not rebuilt: {why}");
            }
        }
    });
}

/// The applet's earlier private frost value: the compositor would prefer it over the system's. Remove it.
pub fn drop_private_frost() {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| std::path::PathBuf::from(home).join(".config")));
    if let Some(base) = base {
        let _ = std::fs::remove_file(base.join("cosmic/net.mesmerize.Glass/v1/frost"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opacity_survives_the_round_trip() {
        for step in 0..=20 {
            let opacity = step as f32 / 20.0;
            let back = alpha_map(opacity).guess_offset();
            assert!((back - opacity).abs() < 0.01, "{opacity} came back as {back}");
        }
    }

    #[test]
    fn a_wheel_notch_is_one_frost_level() {
        for parts in [1, 8, 20] {
            let mut glass = Glass { frost: 0, opacity: 0.5 };
            let mut rest = 0.0;
            for (way, ends) in [(1.0, 1..=FROST_MAX + 2), (-1.0, 1..=FROST_MAX + 2)] {
                for notch in ends {
                    for _ in 0..parts {
                        glass.frost = frost_level(glass.frost_after(way / parts as f32, &mut rest));
                    }
                    let up = notch.min(FROST_MAX);
                    assert_eq!(glass.frost, if way > 0.0 { up } else { FROST_MAX - up }, "{parts} parts, notch {notch}");
                }
            }
        }
    }

    #[test]
    fn wheel_events_that_come_twice_count_once() {
        let start = Instant::now();
        let count = |events: &[(u64, f32)]| {
            let mut last = None;
            events.iter().filter(|(ms, n)| !is_twin(*n, start + Duration::from_millis(*ms), &mut last)).count()
        };
        assert_eq!(count(&[(0, 1.0), (0, 1.0)]), 1);
        assert_eq!(count(&[(0, 1.0), (0, 1.0), (1, 1.0), (1, 1.0)]), 2);
        assert_eq!(count(&[(0, 1.0), (30, 1.0), (60, -1.0)]), 3);
    }

    #[test]
    fn frost_levels_cover_the_slider() {
        assert_eq!(frost_level(0.0), 0);
        assert_eq!(frost_level(1.0), FROST_MAX);
        assert_eq!(frost_level(2.0), FROST_MAX);
        for level in 0..=FROST_MAX {
            let glass = Glass { frost: level, opacity: 0.5 };
            assert_eq!(frost_level(glass.frost_unit()), level);
        }
    }

    /// Against a private config folder: both values reach the dark and light themes and their builders,
    /// the themes are rebuilt, and reading back gives what was set.
    #[test]
    fn writes_reach_both_themes_and_read_back() {
        let dir = std::env::temp_dir().join(format!("mesmer-glass-system-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // SAFETY: the only test that touches the environment or the config folder.
        unsafe { std::env::set_var("XDG_CONFIG_HOME", &dir) };
        set_frost(9);
        set_opacity(0.2);
        std::thread::sleep(REBUILD_AFTER * 4);
        let got = Glass::read();
        assert_eq!(got.frost, 9);
        assert!((got.opacity - 0.2).abs() < 0.01, "{}", got.opacity);
        for name in ["Dark", "Dark.Builder", "Light", "Light.Builder"] {
            let v2 = dir.join(format!("cosmic/com.system76.CosmicTheme.{name}/v2"));
            assert_eq!(std::fs::read_to_string(v2.join("frosted")).unwrap().trim(), "High2", "{name}");
            assert!(v2.join("alpha_map").exists(), "{name}");
        }
        // the rebuild wrote the derived colours too
        assert!(dir.join("cosmic/com.system76.CosmicTheme.Dark/v2/background").exists());
        let light = Theme::get_entry(&Theme::light_config().unwrap()).map_err(|e| e.0).unwrap();
        assert_eq!(Glass::of(&light), Glass { frost: 9, opacity: got.opacity });
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
