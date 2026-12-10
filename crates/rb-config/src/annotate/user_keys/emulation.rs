//! The user settings keys of the Emulation category (`settings.json`), in display order.

use rb_settings::Category;

use crate::annotate::{KeyDef, key};

/// The Emulation category's keys, in their order.
pub(super) const KEYS: &[KeyDef] = &[
    // What the emulation shortcuts switch to, and the own geolocation presets (RB-080-10).
    key(
        "emulation.defaultGeolocation",
        Category::Emulation,
        "geo-time-cpu",
    ),
    key(
        "emulation.geolocationPresets",
        Category::Emulation,
        "geo-time-cpu",
    ),
    key(
        "emulation.defaultTimezone",
        Category::Emulation,
        "geo-time-cpu",
    ),
    key(
        "emulation.defaultCpuThrottling",
        Category::Emulation,
        "geo-time-cpu",
    ),
    // The pseudo-localisation of the page (RB-092-02).
    key(
        "emulation.pseudoLocale.factor",
        Category::Emulation,
        "text-direction",
    ),
    key(
        "emulation.pseudoLocale.accents",
        Category::Emulation,
        "text-direction",
    ),
    key(
        "emulation.pseudoLocale.rtl",
        Category::Emulation,
        "text-direction",
    ),
    // The page clock and the animation rates (RB-094-07).
    key(
        "emulation.clock.default",
        Category::Emulation,
        "clock-animations",
    ),
    key(
        "emulation.clock.speed",
        Category::Emulation,
        "clock-animations",
    ),
    key(
        "emulation.animationRates",
        Category::Emulation,
        "clock-animations",
    ),
    key(
        "emulation.animationStepMs",
        Category::Emulation,
        "clock-animations",
    ),
];
