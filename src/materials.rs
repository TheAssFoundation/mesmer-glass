// SPDX-License-Identifier: MIT

//! The Mineral Glass materials, grouped by how the surface looks, and the shared settings store.
//!
//! The store is cosmic-config `net.mesmerize.Glass` version 1 (files under
//! `~/.config/cosmic/net.mesmerize.Glass/v1/`): one small file per key, so the compositor, widgets and
//! the cursor can read and watch the same values the applet writes.

use cosmic::cosmic_config::{Config, ConfigGet, ConfigSet};

pub const STORE_ID: &str = "net.mesmerize.Glass";
pub const STORE_VERSION: u64 = 1;
pub const DEFAULT_MATERIAL: &str = "liquid";
/// Default refraction: double the first value tried (0.06), as in the iced tester.
pub const DEFAULT_REFRACTION: f32 = 0.12;
/// The most refraction. The compositor has the same limit.
pub const MAX_REFRACTION: f32 = 0.3;
/// Colour fringe at the rim; the same default as the compositor (liquidGL's 0.8 is far too wide on a desktop).
pub const DEFAULT_ABERRATION: f32 = 0.2;

/// The lens settings, as the popup sets them.
#[derive(Debug, Clone, Copy)]
pub struct Settings {
    pub refraction: f32,
    pub frost: f32,
    /// Colour fringe (chromatic aberration) at the rim, 0 to 1.
    pub aberration: f32,
    /// How much the inside of a window enlarges what is behind it, 0.5 to 2.
    pub magnify: f32,
    pub tilt_x: f32,
    pub tilt_y: f32,
    pub reveal: f32,
    pub shadow: f32,
}

pub struct Material {
    pub key: &'static str,
    pub name: &'static str,
    /// Its shader runs in Mesmerize. The others are listed, greyed, until theirs is ported.
    pub ported: bool,
}

pub struct Category {
    pub name: &'static str,
    pub materials: &'static [Material],
}

const fn m(key: &'static str, name: &'static str) -> Material {
    Material { key, name, ported: true }
}

/// Listed, greyed: the compositor does not draw it yet.
const fn later(key: &'static str, name: &'static str) -> Material {
    Material { key, name, ported: false }
}

/// Grouped by look (owner's choice, 2026-12-23). Names as in Mineral Glass.
pub const CATEGORIES: &[Category] = &[
    Category {
        name: "Clear glass",
        materials: &[
            m("liquid", "LiquidGL"),
            m("acrylic", "AcrylicGL"),
            m("quartz", "QuartzGL"),
            m("diamond", "DiamondGL"),
            m("aquamarine", "AquamarineGL"),
        ],
    },
    Category {
        name: "Frosted & milky",
        materials: &[
            m("milky-opal", "Milky OpalGL"),
            m("jade", "JadeGL"),
            m("rose-quartz", "Rose QuartzGL"),
            m("pumice", "PumiceGL"),
            m("libyan-desert-glass", "Libyan Desert GlassGL"),
            m("agate", "AgateGL"),
        ],
    },
    Category {
        name: "Bright gems",
        materials: &[
            m("emerald", "EmeraldGL"),
            m("ruby", "RubyGL"),
            m("sapphire", "SapphireGL"),
            m("topaz", "TopazGL"),
            m("garnet", "GarnetGL"),
            m("alexandrite", "AlexandriteGL"),
            m("amethyst", "AmethystGL"),
            m("citrine", "CitrineGL"),
            m("tourmaline", "TourmalineGL"),
            m("amber", "AmberGL"),
            m("fluorite", "FluoriteGL"),
        ],
    },
    Category {
        name: "Dark & smoky",
        materials: &[
            m("black-opal", "Black OpalGL"),
            m("obsidian", "ObsidianGL"),
            m("snowflake-obsidian", "Snowflake ObsidianGL"),
            m("smoky-quartz", "Smoky QuartzGL"),
            m("onyx", "OnyxGL"),
            m("moldavite", "MoldaviteGL"),
            m("tektite", "TektiteGL"),
        ],
    },
    Category {
        name: "Stone",
        materials: &[
            m("granite", "GraniteGL"),
            m("marble", "MarbleGL"),
            m("basalt", "BasaltGL"),
            m("slate", "SlateGL"),
            m("sandstone", "SandstoneGL"),
            m("travertine", "TravertineGL"),
            m("jasper", "JasperGL"),
            m("malachite", "MalachiteGL"),
            m("lapis-lazuli", "Lapis LazuliGL"),
        ],
    },
    Category {
        name: "Metallic & iridescent",
        materials: &[
            m("patina", "PatinaGL"),
            m("labradorite", "LabradoriteGL"),
            m("rainbow-obsidian", "Rainbow ObsidianGL"),
            m("tiger-eye", "Tiger EyeGL"),
            m("pyrite", "PyriteGL"),
            m("bismuth", "BismuthGL"),
            m("geode", "GeodeGL"),
        ],
    },
    Category {
        name: "Animated",
        materials: &[later("slime", "SlimeGL"), later("riptide", "RiptideGL"), later("retro", "RetroGL")],
    },
];

pub fn find(key: &str) -> Option<(usize, &'static Material)> {
    CATEGORIES.iter().enumerate().find_map(|(index, category)| {
        category.materials.iter().find(|m| m.key == key).map(|m| (index, m))
    })
}

/// The stone whose flash can travel by itself.
pub fn has_sweep(key: &str) -> bool {
    key == "labradorite"
}

/// A stored material that is unknown or not ported yet falls back to the default.
pub fn usable(key: &str) -> &'static str {
    match find(key) {
        Some((_, material)) if material.ported => material.key,
        _ => DEFAULT_MATERIAL,
    }
}

pub fn defaults() -> Settings {
    Settings {
        refraction: DEFAULT_REFRACTION,
        frost: 0.0,
        aberration: DEFAULT_ABERRATION,
        magnify: 2.0,
        tilt_x: 0.0,
        tilt_y: 0.0,
        reveal: 1.0,
        shadow: 0.0,
    }
}

/// The shared store. Without a usable config folder the applet still works; nothing is kept.
pub struct Store(Option<Config>);

impl Store {
    pub fn open() -> Self {
        Self(
            Config::new(STORE_ID, STORE_VERSION)
                .inspect_err(|why| tracing::warn!("glass settings are not kept: {why}"))
                .ok(),
        )
    }

    fn number(&self, key: &str, lo: f32, hi: f32, default: f32) -> f32 {
        self.0
            .as_ref()
            .and_then(|config| config.get::<f32>(key).ok())
            .filter(|value| value.is_finite())
            .map_or(default, |value| value.clamp(lo, hi))
    }

    pub fn material(&self) -> &'static str {
        let stored = self.0.as_ref().and_then(|config| config.get::<String>("material").ok());
        usable(stored.as_deref().unwrap_or(DEFAULT_MATERIAL))
    }

    /// Whether labradorite's sweep plays; the compositor's default is the same.
    pub fn sweep(&self) -> bool {
        self.0.as_ref().and_then(|config| config.get::<bool>("sweep").ok()).unwrap_or(true)
    }

    pub fn set_sweep(&self, on: bool) {
        if let Some(config) = &self.0
            && let Err(why) = config.set("sweep", on)
        {
            tracing::warn!("glass sweep not saved: {why}");
        }
    }

    pub fn settings(&self) -> Settings {
        let d = defaults();
        Settings {
            refraction: self.number("refraction", 0.0, MAX_REFRACTION, d.refraction),
            frost: self.number("frost", 0.0, 1.0, d.frost),
            aberration: self.number("aberration", 0.0, 1.0, d.aberration),
            magnify: self.number("magnify", 0.5, 2.0, d.magnify),
            tilt_x: self.number("tilt_x", -45.0, 45.0, d.tilt_x),
            tilt_y: self.number("tilt_y", -45.0, 45.0, d.tilt_y),
            reveal: self.number("reveal", 0.0, 1.0, d.reveal),
            shadow: self.number("shadow", 0.0, 1.0, d.shadow),
        }
    }

    pub fn set_number(&self, key: &str, value: f32) {
        if let Some(config) = &self.0
            && let Err(why) = config.set(key, value)
        {
            tracing::warn!("glass setting {key} not saved: {why}");
        }
    }

    pub fn set_material(&self, key: &str) {
        if let Some(config) = &self.0
            && let Err(why) = config.set("material", key.to_string())
        {
            tracing::warn!("glass material not saved: {why}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forty_eight_materials_each_once() {
        let mut keys: Vec<_> = CATEGORIES.iter().flat_map(|c| c.materials.iter().map(|m| m.key)).collect();
        assert_eq!(keys.len(), 48);
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), 48, "a material is listed twice");
    }

    #[test]
    fn same_set_as_mineral_glass() {
        // The picker of Mineral Glass 0.4.7 (effect/kcm/materialpicker.h).
        let theirs = "acrylic liquid milky-opal black-opal slime riptide retro diamond emerald ruby sapphire \
            topaz garnet alexandrite jade amber labradorite fluorite aquamarine tourmaline malachite amethyst \
            citrine quartz rose-quartz smoky-quartz agate onyx obsidian snowflake-obsidian rainbow-obsidian \
            moldavite tektite libyan-desert-glass pumice granite marble basalt slate sandstone travertine \
            patina lapis-lazuli tiger-eye jasper geode pyrite bismuth";
        for key in theirs.split_whitespace() {
            assert!(find(key).is_some(), "{key} is missing");
        }
        assert_eq!(theirs.split_whitespace().count(), 48);
    }

    #[test]
    fn all_but_the_animated_ones_are_live_and_liquid_is_the_default() {
        let greyed: Vec<_> =
            CATEGORIES.iter().flat_map(|c| c.materials.iter()).filter(|m| !m.ported).map(|m| m.key).collect();
        assert_eq!(greyed, ["slime", "riptide", "retro"]);
        assert_eq!(usable("pumice"), "pumice");
        assert_eq!(usable("slime"), "liquid");
        assert_eq!(usable("no-such"), "liquid");
        assert_eq!(usable("liquid"), "liquid");
    }

    #[test]
    fn the_sweep_belongs_to_a_listed_material() {
        assert!(has_sweep(find("labradorite").unwrap().1.key));
        assert!(!has_sweep(DEFAULT_MATERIAL));
    }

    #[test]
    fn pumice_is_with_the_frosted_ones() {
        assert_eq!(CATEGORIES[find("pumice").unwrap().0].name, "Frosted & milky");
    }
}
