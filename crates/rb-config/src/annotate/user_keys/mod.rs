//! The key table of the user settings (`settings.json`), re-exported from `annotate`: one module
//! per settings category, joined in at compile time. Within a category the keys keep their
//! display order; `x-order` counts per category and section, so the order of the categories does
//! not change it.

use rb_settings::Category;

use super::{KeyDef, key};

mod advanced;
mod automation;
mod breakpoints;
mod capture;
mod devtools;
mod emulation;
mod engines;
mod general;
mod layout;
mod plugins;
mod project;
mod reload;
mod security;
mod shortcuts;

/// The keys of the user settings (`settings.json`), category by category, each in display order.
pub const USER_KEYS: &[KeyDef] = &ALL;

/// The categories' tables, in this order.
const PARTS: &[&[KeyDef]] = &[
    general::KEYS,
    layout::KEYS,
    advanced::KEYS,
    automation::KEYS,
    security::KEYS,
    engines::KEYS,
    devtools::KEYS,
    reload::KEYS,
    shortcuts::KEYS,
    breakpoints::KEYS,
    emulation::KEYS,
    plugins::KEYS,
    project::KEYS,
    capture::KEYS,
];

const ALL: [KeyDef; total(PARTS)] = concat(PARTS);

/// How many keys `parts` hold together.
const fn total(parts: &[&[KeyDef]]) -> usize {
    let mut count = 0;
    let mut part = 0;
    while part < parts.len() {
        count += parts[part].len();
        part += 1;
    }
    count
}

/// `parts` one after the other, as one array of `N` keys (`N` their [`total`]).
const fn concat<const N: usize>(parts: &[&[KeyDef]]) -> [KeyDef; N] {
    let mut all = [key("", Category::General, ""); N];
    let mut index = 0;
    let mut part = 0;
    while part < parts.len() {
        let mut next = 0;
        while next < parts[part].len() {
            all[index] = parts[part][next];
            index += 1;
            next += 1;
        }
        part += 1;
    }
    all
}
