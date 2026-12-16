//! The settings menu's new look, as Darner's F1 menu draws it: the whole
//! picture in a plum gradient, the tabs along the top, the rows of the tab
//! on the left and what the row picked does on the right. The rows, their
//! values and what changing them does are the menu's (`super::menu`); this
//! file says which tab and section a row is in and how it all looks.
//!
//! Painted on the processor with GDI (Bahnschrift and Verdana) into a
//! picture the size of the output only when something changes, and blended
//! over the game by each pixel's alpha (`larp_gpu::overlay`): the
//! background 20% see-through, the text and the controls solid. The layout
//! is that of a 1920 x 1080 reference, scaled and kept in a 16:9 area in
//! the middle. M switches to the classic panel; if the picture cannot be
//! painted the classic panel is shown instead.

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::Arc;

use larp_game::settings::{Page, When};

use crate::modules::gameinput::mouse;

use super::State;
use super::menu::{
    self, BACK, CONFIRM, DOWN, LEFT, NEXT_PAGE, PREV_PAGE, RESET, RESET_ALL, RIGHT, UP,
};

/// Where the cursor is in the new look.
#[derive(Default)]
pub(super) struct Place {
    tab: usize,
    /// Per tab: the row picked (an index into the tab's rows).
    row: Vec<usize>,
    /// Asking whether to reset the tab's options to their defaults.
    ask_reset: bool,
    /// Choosing a value of the row from its list (Enter opened it): the
    /// value the cursor is on.
    pub(super) choosing: Option<usize>,
    /// The last input came from a pad: its buttons are shown at the foot.
    pub(super) pad: bool,
}

/// A row of a tab: an option (an index into the state's) or the menu's style.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Item {
    Opt(usize),
    Style,
    Console,
    See,
    /// The size of the new look's text.
    Text,
    /// NVIDIA's shader heap.
    Heap,
    /// One of `super::extra::STARTS`.
    Start(usize),
    /// Writes every F10 setting to a shareable `.ini` (`super::share`).
    Export,
    /// Reads such a file, chosen in a dialog, and applies it.
    Import,
    /// The recommended settings for this PC (`super::recommend`): proposed,
    /// applied only on the player's yes.
    Recommend,
    /// Starts the game again (two presses).
    Restart,
    /// Keyboard driving (takes effect after a restart).
    KeyboardDriving,
    /// Rebind a keyboard/mouse action (`mouse::CONTROLS[idx]`).
    Bind(usize),
    /// Reset all keyboard/mouse bindings to defaults.
    ResetBinds,
}

struct Section {
    title: &'static str,
    items: Vec<Item>,
}

struct Tab {
    name: &'static str,
    sections: Vec<Section>,
}

/// The options' places: tab, then its sections and their keys. A
/// key that is not an option is passed over; `*` is a special item, `+` a start option.
const LAYOUT: &[(&str, &[(&str, &[&str])])] = &[
    (
        "look.tab.display",
        &[
            (
                "look.section.output",
                &[
                    "*console",
                    "+display_mode",
                    "resolution",
                    "frame_rate",
                    "sync_interval",
                    "+low_vram",
                ],
            ),
            ("look.section.image", &["gamma", "exposure"]),
            ("look.section.language", &["language"]),
            ("look.section.output", &["+stretch"]),
            (
                "look.section.menu",
                &[
                    "*style",
                    "*see",
                    "*text",
                    "*recommend",
                    "*export",
                    "*import",
                    "*restart",
                ],
            ),
        ],
    ),
    (
        "Gráficos y RT",
        &[
            (
                "Ray Tracing (RT)",
                &[
                    "+rt_host",
                    "bvh_quality",
                    "rt_directional_shadows",
                    "rt_local_shadows",
                    "rt_lod_light_shadows",
                    "rt_dynamic_shadows",
                ],
            ),
            (
                "Iluminación, VRS y Sombras",
                &[
                    "global_illumination_quality",
                    "lighting_quality",
                    "vrs_enabled",
                    "reflection_quality",
                    "ssro_sample_count",
                    "directional_shadow_quality",
                    "local_shadow_quality",
                    "shadow_soft_shadows",
                    "shadow_grass_shadows",
                    "shadow_long_shadows",
                    "shadow_particle_shadows",
                    "async_compute_enabled",
                    "transfer_queues_enabled",
                ],
            ),
            (
                "Agua, Volumetría y Geometría",
                &[
                    "tessellation",
                    "tree_quality",
                    "tree_tessellation_enabled",
                    "particle_quality",
                    "volumetrics_quality",
                    "volumetrics_lighting_quality",
                    "volumetrics_shadow_quality",
                    "volumetrics_raymarch_resolution_unclamped",
                    "world_height_shadow_quality",
                    "hair_detail_quality",
                    "prop_lod_scale",
                    "object_detail_distance",
                    "water_quality",
                    "water_lighting_quality",
                    "water_reflection_res_x",
                    "water_reflection_res_y",
                    "water_reflection_ssr",
                    "water_simulation_quality",
                    "water_tessellation_quality",
                    "small_cull_threshold",
                ],
            ),
        ],
    ),
    (
        "look.tab.upscaling",
        &[
            (
                "look.section.upscaler",
                &[
                    "upscaler",
                    "scaling_mode",
                    "upscaler_mode",
                    "upscaler_sharpening",
                    "+dynamic_resolution",
                ],
            ),
            (
                "look.section.detail",
                &[
                    "taa",
                    "texture_detail",
                    "object_detail_distance",
                    "grass_lod",
                    "texture_level_bias",
                    "+graphics_preset",
                ],
            ),
        ],
    ),
    (
        "look.tab.frames",
        &[
            (
                "look.section.generation",
                &["frame_generation", "frame_generator", "+fg_backend"],
            ),
            ("look.section.compat", &["+mfg_unlocker"]),
            ("look.section.latency", &["reflex", "antilag2"]),
            (
                "look.section.blur",
                &["motion_blur", "motion_blur_limit", "motion_blur_scale"],
            ),
        ],
    ),
    (
        "look.tab.controls",
        &[
            (
                "look.section.mouse",
                &["+sensitivity", "+invert_y", "+wheel_invert"],
            ),
            (
                "look.section.camera",
                &["first_person", "+vehicle_auto_center"],
            ),
            ("look.section.vehicle", &["*keyboard_driving"]),
            ("Teclado (Reasignar teclas)", &["*binds", "*reset_binds"]),
            (
                "look.section.pad",
                &[
                    "+controls",
                    "+prompts",
                    "+ds_triggers",
                    "+ds_trigger_strength",
                    "+ds_lightbar",
                    "+ds_haptics",
                    "+haptics_gain",
                ],
            ),
        ],
    ),
    (
        "look.tab.hud",
        &[
            ("look.section.indicators", &["+advisor"]),
            (
                "look.section.panels",
                &[
                    "+panel_shown",
                    "+perf_overlay",
                    "+panel_corner",
                    "+panel_scale",
                    "+panel_opacity",
                    "+panel_color",
                ],
            ),
            ("look.section.panel_small", &["+panel_small_detail"]),
        ],
    ),
    (
        "look.tab.memory",
        &[(
            "look.section.memory",
            &["+stream_budget", "+card_budget", "*heap", "nvapi_cvv"],
        )],
    ),
];

/// The untested options' tabs, by their keys.
const UNTESTED_TABS: [&str; 4] = [
    "look.tab.quality",
    "look.tab.shadows",
    "look.tab.textures",
    "look.tab.water",
];

fn untested_tab(key: &str) -> usize {
    if key.contains("shadow") || key.starts_with("rt_") {
        1
    } else if key.starts_with("water") || key.starts_with("volumetrics") {
        3
    } else if key.starts_with("tex_")
        || key.contains("lod")
        || key.contains("texture")
        || key.contains("mip")
        || key.contains("cull")
        || key.contains("decoration")
        || key == "object_detail_distance"
    {
        2
    } else {
        0
    }
}

/// The tabs with the options there are, every option in one of them.
fn tabs(s: &State) -> Vec<Tab> {
    let find = |key: &str| s.opts.iter().position(|o| o.def.key == key);
    let mut placed = vec![false; s.opts.len()];
    let mut tabs: Vec<Tab> = LAYOUT
        .iter()
        .map(|(name, sections)| Tab {
            name,
            sections: sections
                .iter()
                .map(|(title, keys)| Section {
                    title,
                    items: keys
                        .iter()
                        .filter_map(|&k| {
                            if k == "*style" {
                                return Some(Item::Style);
                            }
                            if k == "*see" {
                                return Some(Item::See);
                            }
                            if k == "*text" {
                                return Some(Item::Text);
                            }
                            if k == "*heap" {
                                return Some(Item::Heap);
                            }
                            if k == "*restart" {
                                return Some(Item::Restart);
                            }
                            if k == "*export" {
                                return Some(Item::Export);
                            }
                            if k == "*import" {
                                return Some(Item::Import);
                            }
                            if k == "*recommend" {
                                return Some(Item::Recommend);
                            }
                            if k == "*keyboard_driving" {
                                return Some(Item::KeyboardDriving);
                            }
                            if k == "*reset_binds" {
                                return Some(Item::ResetBinds);
                            }
                            if k == "*binds" {
                                return None;
                            }
                            if let Some(key) = k.strip_prefix('+') {
                                return super::extra::start(key).map(Item::Start);
                            }
                            if k == "*console" {
                                return Some(Item::Console);
                            }
                            let o = find(k)?;
                            placed[o] = true;
                            Some(Item::Opt(o))
                        })
                        .chain(if keys.contains(&"*binds") {
                            (0..mouse::CONTROLS.len())
                                .map(Item::Bind)
                                .collect::<Vec<_>>()
                        } else {
                            Vec::new()
                        })
                        .collect(),
                })
                .collect(),
        })
        .collect();
    // Tested options this layout does not name: under "Other" in the first tab.
    let other: Vec<Item> = (0..s.opts.len())
        .filter(|&o| !placed[o] && s.opts[o].def.page == Page::Picture)
        .map(Item::Opt)
        .collect();
    tabs[0].sections.push(Section {
        title: "look.section.other",
        items: other,
    });
    let mut untested: Vec<Vec<Item>> = vec![Vec::new(); UNTESTED_TABS.len()];
    for (o, opt) in s.opts.iter().enumerate() {
        if opt.def.page == Page::Untested {
            untested[untested_tab(opt.def.key)].push(Item::Opt(o));
        }
    }
    for (name, items) in UNTESTED_TABS.iter().zip(untested) {
        tabs.push(Tab {
            name,
            sections: vec![Section {
                title: "look.section.untested",
                items,
            }],
        });
    }
    for t in &mut tabs {
        t.sections.retain(|s| !s.items.is_empty());
    }
    tabs.retain(|t| !t.sections.is_empty());
    tabs
}

fn rows(tab: &Tab) -> Vec<Item> {
    tab.sections
        .iter()
        .flat_map(|s| s.items.iter().copied())
        .collect()
}

fn t(key: &str) -> &str {
    larp_core::i18n::lookup(key).unwrap_or(key)
}

/// The new look's share of a press: `act`, the actions pressed or repeating.
/// How many values a row has and the index of the one it has, in the order
/// the help lists them; none for a row whose value is not chosen here.
fn values_of(s: &State, item: &Item) -> Option<(usize, usize)> {
    match *item {
        Item::Opt(o) if s.opts[o].env.is_none() => Some((
            s.opts[o].def.choices.len() + 1,
            menu::index(s.opts[o].wanted),
        )),
        Item::Style => Some((2, usize::from(menu::classic(s)))),
        Item::Text => Some((
            TEXTS.len(),
            TEXTS
                .iter()
                .position(|t| t.0 == text_size(s).0)
                .unwrap_or(0),
        )),
        Item::Heap => {
            let now = super::extra::asked().or(super::extra::heap().flatten());
            Some((
                super::extra::HEAPS.len(),
                super::extra::HEAPS
                    .iter()
                    .position(|&mb| Some(mb) == now)
                    .unwrap_or(0),
            ))
        }
        Item::Start(i) if !super::extra::fixed(i) => Some((
            super::extra::STARTS[i].values.len(),
            super::extra::current(s, i),
        )),
        Item::See => Some((
            menu::SEES.len(),
            menu::SEES
                .iter()
                .position(|&v| v == menu::see(s))
                .unwrap_or(0),
        )),
        Item::Console if !menu::console_fixed() => Some((2, usize::from(menu::series_s(s)))),
        Item::KeyboardDriving => Some((2, usize::from(mouse::keyboard_driving_wanted()))),
        _ => None,
    }
}

/// The row given its value `to`, an index as [`values_of`] counts.
fn set_to(s: &mut State, item: Item, to: usize) {
    match item {
        Item::Opt(o) => {
            if menu::index(s.opts[o].wanted) != to {
                menu::change(s, o, menu::pick(to));
            }
        }
        Item::Style => {
            if (to == 1) != menu::classic(s) {
                menu::switch_style(s);
            }
        }
        Item::Text => menu::set_value(s, "text", (to != 0).then_some(TEXTS[to].0)),
        Item::Heap => {
            let mb = super::extra::HEAPS[to];
            let now = super::extra::asked().or(super::extra::heap().flatten());
            if Some(mb) != now && !super::extra::set_heap(mb) {
                s.menu.note = Some(t("look.heap.refused").to_owned());
            }
        }
        Item::Start(i) => {
            if super::extra::current(s, i) != to {
                super::extra::set(s, i, to);
            }
        }
        Item::See => menu::set_see(s, menu::SEES[to]),
        Item::Console => {
            if (to == 1) != menu::series_s(s) {
                menu::switch_console(s);
            }
        }
        Item::KeyboardDriving => menu::set_keyboard_driving(s, to != 0),
        Item::Restart
        | Item::Export
        | Item::Import
        | Item::Recommend
        | Item::Bind(_)
        | Item::ResetBinds => {}
    }
}

/// The new look's share of a press: `act`, the actions pressed or repeating.
pub(super) fn act_on(s: &mut State, act: u32) {
    let tabs = tabs(s);
    let n = tabs.len();
    s.menu.look.row.resize(n, 0);
    s.menu.look.tab = s.menu.look.tab.min(n - 1);
    let tab = s.menu.look.tab;
    let list = rows(&tabs[tab]);
    let at = s.menu.look.row[tab].min(list.len().saturating_sub(1));
    let armed = s.menu.note.as_deref() == Some(t("look.restart.again"));
    s.menu.note = None;
    // Reset the tab? Yes or no, nothing else.
    if s.menu.look.ask_reset {
        if act & CONFIRM != 0 {
            for item in &list {
                if let Item::Opt(o) = *item
                    && s.opts[o].env.is_none()
                {
                    menu::change(s, o, None);
                }
            }
            s.menu.look.ask_reset = false;
        } else if act & BACK != 0 {
            s.menu.look.ask_reset = false;
        }
        return;
    }
    // Choosing from the row's list: up and down move, Enter takes, back leaves.
    if let Some(k) = s.menu.look.choosing {
        let Some((n, _)) = list.get(at).and_then(|i| values_of(s, i)) else {
            s.menu.look.choosing = None;
            return;
        };
        if act & UP != 0 {
            s.menu.look.choosing = Some((k + n - 1) % n);
        } else if act & DOWN != 0 {
            s.menu.look.choosing = Some((k + 1) % n);
        } else if act & CONFIRM != 0 {
            s.menu.look.choosing = None;
            set_to(s, list[at], k);
        } else if act & BACK != 0 {
            s.menu.look.choosing = None;
        }
        return;
    }
    if act & UP != 0 {
        s.menu.look.row[tab] = (at + list.len() - 1) % list.len();
    } else if act & DOWN != 0 {
        s.menu.look.row[tab] = (at + 1) % list.len();
    } else if act & PREV_PAGE != 0 {
        s.menu.look.tab = (tab + n - 1) % n;
    } else if act & NEXT_PAGE != 0 {
        s.menu.look.tab = (tab + 1) % n;
    } else if act & RESET_ALL != 0 {
        s.menu.look.ask_reset = true;
    } else if act & CONFIRM != 0
        && let Some((n, now)) = list.get(at).and_then(|i| values_of(s, i))
        && n > 2
    {
        s.menu.look.choosing = Some(now);
    } else if act & (LEFT | RIGHT | CONFIRM | RESET) != 0 {
        let back = act & LEFT != 0;
        match list.get(at) {
            Some(Item::Export) => {
                if act & CONFIRM != 0 {
                    s.menu.note = Some(super::share::export(s));
                }
            }
            Some(Item::Import) => {
                if act & CONFIRM != 0 {
                    s.menu.note = Some(super::share::start_import(s));
                }
            }
            Some(Item::Recommend) => {
                if act & CONFIRM != 0 {
                    super::recommend::open(s, false);
                }
            }
            Some(Item::Restart) => {
                if act & CONFIRM != 0 {
                    if !armed {
                        s.menu.note = Some(t("look.restart.again").to_owned());
                    } else if !super::extra::restart() {
                        s.menu.note = Some(t("look.restart.failed").to_owned());
                    }
                }
            }
            Some(Item::Style) => {
                if act & RESET == 0 || menu::classic(s) {
                    menu::switch_style(s);
                }
            }
            Some(Item::Text) => {
                let now = TEXTS
                    .iter()
                    .position(|t| t.0 == text_size(s).0)
                    .unwrap_or(0);
                let n = TEXTS.len();
                let to = if act & RESET != 0 {
                    0
                } else if back {
                    (now + n - 1) % n
                } else {
                    (now + 1) % n
                };
                menu::set_value(s, "text", (to != 0).then_some(TEXTS[to].0));
            }
            Some(Item::Heap) => {
                if act & RESET == 0 {
                    let now = super::extra::asked().or(super::extra::heap().flatten());
                    let to = match now {
                        Some(1024) if !back => 2048,
                        Some(2048) if back => 1024,
                        Some(mb @ (1024 | 2048)) => mb,
                        _ => {
                            if back {
                                2048
                            } else {
                                1024
                            }
                        }
                    };
                    if Some(to) != now && !super::extra::set_heap(to) {
                        s.menu.note = Some(t("look.heap.refused").to_owned());
                    }
                }
            }
            Some(&Item::Start(i)) if super::extra::STARTS[i].key == "graphics_preset" => {
                if act & CONFIRM != 0 {
                    super::extra::toggle_performance_preset(s);
                } else if act & RIGHT != 0 {
                    super::extra::apply_performance_preset(s);
                } else if act & (RESET | LEFT) != 0 {
                    super::extra::restore_performance_preset(s);
                }
            }
            Some(&Item::Start(i)) if super::extra::fixed(i) => {
                s.menu.note = Some(t("look.start.fixed").to_owned());
            }
            Some(&Item::Start(i)) => {
                let n = super::extra::STARTS[i].values.len();
                let now = super::extra::current(s, i);
                let to = if act & RESET != 0 {
                    0
                } else if back {
                    (now + n - 1) % n
                } else {
                    (now + 1) % n
                };
                super::extra::set(s, i, to);
            }
            Some(Item::See) => {
                let now = menu::SEES
                    .iter()
                    .position(|&v| v == menu::see(s))
                    .unwrap_or(2);
                let count = menu::SEES.len();
                let to = if act & RESET != 0 {
                    menu::SEE_DEFAULT
                } else {
                    menu::SEES[if back {
                        (now + count - 1) % count
                    } else {
                        (now + 1) % count
                    }]
                };
                menu::set_see(s, to);
            }
            Some(Item::Console) if menu::console_fixed() => {
                s.menu.note = Some(t("look.console.cli").to_owned());
            }
            Some(Item::Console) => {
                if act & RESET == 0 || menu::series_s(s) {
                    menu::switch_console(s);
                }
            }
            Some(Item::KeyboardDriving) => {
                let now = usize::from(mouse::keyboard_driving_wanted());
                let to = if act & RESET != 0 { 0 } else { 1 - now };
                if to != now {
                    menu::set_keyboard_driving(s, to != 0);
                }
            }
            Some(&Item::Bind(control_idx)) => {
                if act & RESET != 0 {
                    let meta = mouse::CONTROLS[control_idx];
                    if let Ok(path) = mouse::clear_control(meta.key) {
                        s.menu.note = Some(format!(
                            "Tecla limpiada: {} ({})",
                            meta.label,
                            path.file_name().unwrap_or_default().to_string_lossy()
                        ));
                    }
                } else if act & CONFIRM != 0 {
                    mouse::set_capturing_rebind(true);
                    s.menu.rebind = Some(menu::Rebind {
                        control_idx,
                        wait_release: true,
                    });
                    s.menu.note = Some(
                        "Presiona cualquier tecla o botón lateral (ESC cancelar, SUPR limpiar)."
                            .to_owned(),
                    );
                }
            }
            Some(Item::ResetBinds) => {
                if act & CONFIRM != 0 {
                    match mouse::reset_defaults() {
                        Ok(path) => {
                            s.menu.note = Some(format!(
                                "Controles de teclado restaurados ({}).",
                                path.file_name().unwrap_or_default().to_string_lossy()
                            ));
                        }
                        Err(e) => {
                            s.menu.note = Some(format!("Error al restaurar controles: {e}"));
                        }
                    }
                }
            }
            Some(&Item::Opt(o)) => match s.opts[o].def.env.filter(|_| s.opts[o].env.is_some()) {
                Some(var) => {
                    s.menu.note = Some(larp_core::i18n::format("menu.note.fixed_by_env", &[&var]))
                }
                None if act & RESET != 0 => menu::change(s, o, None),
                None => {
                    let count = s.opts[o].def.choices.len() + 1;
                    let now = menu::index(s.opts[o].wanted);
                    let next = if back {
                        (now + count - 1) % count
                    } else {
                        (now + 1) % count
                    };
                    menu::change(s, o, menu::pick(next));
                }
            },
            None => {}
        }
    } else if act & BACK != 0 {
        menu::close(s);
    }
}

/// A row's control at the right of the list.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Control {
    /// Off or on, as a switch.
    Switch(bool),
    /// One of a list: the value, its place ("2 / 5") and both arrows.
    Choice,
}

/// A line of the list as it is laid out.
#[derive(Clone)]
enum Line {
    Heading(String),
    Row {
        label: String,
        value: String,
        values: Vec<String>,
        control: Control,
        dim: bool,
        pending: bool,
    },
}

/// What the picture shows, read from the state under its lock, so that the
/// painting (at the present) needs nothing of it.
#[derive(Clone)]
struct View {
    chinese: bool,
    title: String,
    tabs: Vec<String>,
    tab: usize,
    lines: Vec<Line>,
    picked: usize,
    help_title: String,
    help_text: String,
    options: Vec<(String, bool)>,
    /// The option the cursor is on while a value is chosen from the list.
    pub(super) choosing: Option<usize>,
    notes: Vec<String>,
    foot_note: Option<String>,
    pad: bool,
    ask_reset: bool,
    see: u8,
    /// The text's own scale (letters and button prompts, not the layout).
    text: f32,
    words: Words,
}

/// The look's own words in the language shown.
#[derive(Clone)]
struct Words {
    options: String,
    buttons: [(String, char); 5],
    reset_title: String,
    reset_text: String,
    yes: String,
    no: String,
}

fn upper(text: &str, chinese: bool) -> String {
    if chinese {
        text.to_owned()
    } else {
        text.to_uppercase()
    }
}

/// The sizes of the new look's text: kept value, message key, scale (as Darner's).
const TEXTS: [(&str, &str, f32); 4] = [
    ("small", "look.text.small", 1.0),
    ("medium", "look.text.medium", 1.12),
    ("large", "look.text.large", 1.25),
    ("xlarge", "look.text.xlarge", 1.4),
];

fn text_size(s: &State) -> (&'static str, &'static str, f32) {
    let kept = menu::value(s, "text");
    TEXTS
        .iter()
        .copied()
        .find(|t| Some(t.0) == kept.as_deref())
        .unwrap_or(TEXTS[0])
}

/// The text size kept in the menu's file, by its name (`small` when none).
pub(super) fn text_name(s: &State) -> &'static str {
    text_size(s).0
}

/// The names of the text sizes, the default first.
pub(super) fn text_names() -> Vec<&'static str> {
    TEXTS.iter().map(|t| t.0).collect()
}

fn heap_name(mb: Option<u32>) -> String {
    match mb {
        Some(mb) => format!("{mb} MiB"),
        None => format!("512 MiB ({})", t("look.heap.driver_default")),
    }
}

fn console_name(series_s: bool) -> &'static str {
    if series_s {
        "Xbox Series S"
    } else {
        "Xbox Series X"
    }
}

fn view(s: &State) -> View {
    let chinese = larp_core::i18n::language().starts_with("zh");
    let tabs = tabs(s);
    let tab = s.menu.look.tab.min(tabs.len() - 1);
    let list = rows(&tabs[tab]);
    let at = s
        .menu
        .look
        .row
        .get(tab)
        .copied()
        .unwrap_or(0)
        .min(list.len().saturating_sub(1));
    let style_words = [
        t("look.menu_style.new").to_owned(),
        t("look.menu_style.classic").to_owned(),
    ];
    let console_words = [
        console_name(false).to_owned(),
        console_name(true).to_owned(),
    ];
    let mut lines = Vec::new();
    let mut picked = 0;
    let mut n = 0;
    let mut pending_any = false;
    for section in &tabs[tab].sections {
        lines.push(Line::Heading(upper(t(section.title), chinese)));
        for item in &section.items {
            if n == at {
                picked = lines.len();
            }
            n += 1;
            lines.push(match *item {
                Item::Style => Line::Row {
                    label: t("look.menu_style.label").to_owned(),
                    value: style_words[usize::from(menu::classic(s))].clone(),
                    values: style_words.to_vec(),
                    control: Control::Choice,
                    dim: false,
                    pending: false,
                },
                Item::Export => Line::Row {
                    label: t("look.share.export.label").to_owned(),
                    value: t("look.share.export.value").to_owned(),
                    values: vec![t("look.share.export.value").to_owned()],
                    control: Control::Choice,
                    dim: false,
                    pending: false,
                },
                Item::Import => Line::Row {
                    label: t("look.share.import.label").to_owned(),
                    value: t("look.share.import.value").to_owned(),
                    values: vec![t("look.share.import.value").to_owned()],
                    control: Control::Choice,
                    dim: false,
                    pending: false,
                },
                Item::Recommend => Line::Row {
                    label: "Ajustes recomendados".to_owned(),
                    value: "Ver propuesta".to_owned(),
                    values: vec!["Ver propuesta".to_owned()],
                    control: Control::Choice,
                    dim: false,
                    pending: false,
                },
                Item::Restart => Line::Row {
                    label: t("look.restart.label").to_owned(),
                    value: t("look.restart.value").to_owned(),
                    values: vec![t("look.restart.value").to_owned()],
                    control: Control::Choice,
                    dim: false,
                    pending: false,
                },
                Item::KeyboardDriving => {
                    let on = mouse::keyboard_driving_wanted();
                    let pending = on != crate::vehicle::keyboard_driving();
                    pending_any |= pending;
                    Line::Row {
                        label: t("controls.keyboard_driving.label").to_owned(),
                        value: t(if on {
                            "menu.choice.on"
                        } else {
                            "menu.choice.off"
                        })
                        .to_owned(),
                        values: vec![
                            t("menu.choice.off").to_owned(),
                            t("menu.choice.on").to_owned(),
                        ],
                        control: Control::Switch(on),
                        dim: false,
                        pending,
                    }
                }
                Item::Bind(idx) => {
                    let meta = mouse::CONTROLS[idx];
                    let listening = s.menu.rebind.is_some_and(|rb| rb.control_idx == idx);
                    let value = if listening {
                        "< Presiona tecla >".to_owned()
                    } else {
                        mouse::format_binding(meta.key)
                    };
                    Line::Row {
                        label: meta.label.to_owned(),
                        value: value.clone(),
                        values: vec![value],
                        control: Control::Choice,
                        dim: false,
                        pending: listening,
                    }
                }
                Item::ResetBinds => Line::Row {
                    label: "Restaurar teclas por defecto".to_owned(),
                    value: "Aplicar".to_owned(),
                    values: vec!["Aplicar".to_owned()],
                    control: Control::Choice,
                    dim: false,
                    pending: false,
                },
                Item::Text => Line::Row {
                    label: t("look.text.label").to_owned(),
                    value: t(text_size(s).1).to_owned(),
                    values: TEXTS.iter().map(|x| t(x.1).to_owned()).collect(),
                    control: Control::Choice,
                    dim: false,
                    pending: false,
                },
                Item::Heap => {
                    let read = super::extra::heap();
                    let pending = super::extra::asked().is_some_and(|a| Some(Some(a)) != read);
                    pending_any |= pending;
                    let shown = super::extra::asked().map(Some).or(read);
                    Line::Row {
                        label: t("look.heap.label").to_owned(),
                        value: shown.map_or_else(|| t("look.heap.unknown").to_owned(), heap_name),
                        values: super::extra::HEAPS
                            .iter()
                            .map(|&mb| heap_name(Some(mb)))
                            .collect(),
                        control: Control::Choice,
                        dim: read.is_none(),
                        pending,
                    }
                }
                Item::Start(i) => {
                    let o = &super::extra::STARTS[i];
                    let at = super::extra::current(s, i);
                    let fixed = super::extra::fixed(i);
                    let values: Vec<String> = o
                        .values
                        .iter()
                        .map(|v| super::extra::name(v.1).to_owned())
                        .collect();
                    let off_on = o.values.len() == 2
                        && o.values.iter().all(|v| v.1.starts_with("menu.choice.o"));
                    Line::Row {
                        label: if o.key == "low_vram" {
                            "Perfil de VRAM".to_owned()
                        } else {
                            t(&format!("look.start.{}.label", o.key)).to_owned()
                        },
                        value: values[at].clone(),
                        control: if off_on {
                            Control::Switch(o.values[at].0 == "1")
                        } else {
                            Control::Choice
                        },
                        values,
                        dim: fixed,
                        pending: false,
                    }
                }
                Item::See => Line::Row {
                    label: t("look.see.label").to_owned(),
                    value: format!("{} %", menu::see(s)),
                    values: menu::SEES.iter().map(|v| format!("{v} %")).collect(),
                    control: Control::Choice,
                    dim: false,
                    pending: false,
                },
                Item::Console => {
                    let chosen = menu::series_s(s);
                    let running = crate::console::current() == crate::console::Console::SeriesS;
                    let pending = !menu::console_fixed() && chosen != running;
                    pending_any |= pending;
                    Line::Row {
                        label: t("look.console.label").to_owned(),
                        value: console_words[usize::from(chosen)].clone(),
                        values: console_words.to_vec(),
                        control: Control::Choice,
                        dim: menu::console_fixed(),
                        pending,
                    }
                }
                Item::Opt(o) => {
                    let opt = &s.opts[o];
                    let label = menu::setting_label(opt.def).to_owned();
                    match &opt.env {
                        Some((text, _)) => Line::Row {
                            label,
                            value: text.clone(),
                            values: vec![text.clone()],
                            control: Control::Choice,
                            dim: true,
                            pending: false,
                        },
                        None => {
                            let values: Vec<String> = std::iter::once(opt.display_text(None))
                                .chain(
                                    (0..opt.def.choices.len()).map(|i| opt.display_text(Some(i))),
                                )
                                .collect();
                            let texts: Vec<&str> = opt.def.choices.iter().map(|c| c.text).collect();
                            let control = match opt.wanted {
                                Some(i) if texts == ["off", "on"] => Control::Switch(i == 1),
                                _ => Control::Choice,
                            };
                            let pending = opt.wanted != opt.running
                                && matches!(opt.when(s.live), When::Start(_));
                            pending_any |= pending;
                            let values: Vec<String> = values
                                .into_iter()
                                .enumerate()
                                .map(|(j, v)| with_size(s, opt, j.checked_sub(1), v))
                                .collect();
                            let value = with_size(s, opt, opt.wanted, opt.display_text(opt.wanted));
                            Line::Row {
                                label,
                                value,
                                values,
                                control,
                                dim: unused(s, opt),
                                pending,
                            }
                        }
                    }
                }
            });
        }
    }
    let (help_title, help_text, options, mut notes) = match list.get(at) {
        Some(Item::Style) => (
            t("look.menu_style.label").to_owned(),
            t("look.menu_style.about").to_owned(),
            vec![(style_words[0].clone(), !menu::classic(s)), (style_words[1].clone(), menu::classic(s))],
            Vec::new(),
        ),
        Some(Item::Export) => (
            t("look.share.export.label").to_owned(),
            larp_core::i18n::format("look.share.export.about", &[&super::share::FILE_NAME]),
            Vec::new(),
            vec![t("look.share.effect").to_owned()],
        ),
        Some(Item::Import) => (
            t("look.share.import.label").to_owned(),
            t("look.share.import.about").to_owned(),
            Vec::new(),
            vec![t("look.share.effect").to_owned()],
        ),
        Some(Item::Recommend) => (
            "Ajustes recomendados".to_owned(),
            "Lo recomendado para este PC según su tarjeta, memoria e hilos, con el motivo de cada cambio. Se propone, nunca se impone: nada cambia sin tu sí.".to_owned(),
            Vec::new(),
            vec!["Presiona Enter para ver la propuesta.".to_owned()],
        ),
        Some(Item::Restart) => (
            t("look.restart.label").to_owned(),
            t("look.restart.about").to_owned(),
            Vec::new(),
            Vec::new(),
        ),
        Some(Item::KeyboardDriving) => (
            t("controls.keyboard_driving.label").to_owned(),
            t("controls.about.keyboard_driving").to_owned(),
            vec![
                (t("menu.choice.off").to_owned(), !mouse::keyboard_driving_wanted()),
                (t("menu.choice.on").to_owned(), mouse::keyboard_driving_wanted()),
            ],
            Vec::new(),
        ),
        Some(&Item::Bind(idx)) => {
            let meta = mouse::CONTROLS[idx];
            (
                meta.label.to_owned(),
                format!(
                    "{} — Actual: {}. Presiona Enter para reasignar (ESC cancela, SUPR limpia, X restaura).",
                    meta.about,
                    mouse::format_binding(meta.key)
                ),
                Vec::new(),
                vec!["Se guarda en controls.ini y aplica al instante.".to_owned()],
            )
        }
        Some(Item::ResetBinds) => (
            "Restaurar controles de teclado".to_owned(),
            "Restaura todas las teclas de teclado y ratón a sus valores predeterminados en controls.ini.".to_owned(),
            Vec::new(),
            vec!["Presiona Enter para restaurar.".to_owned()],
        ),
        Some(Item::Text) => (
            t("look.text.label").to_owned(),
            t("look.text.about").to_owned(),
            TEXTS.iter().map(|x| (t(x.1).to_owned(), x.0 == text_size(s).0)).collect(),
            Vec::new(),
        ),
        Some(Item::Heap) => {
            let read = super::extra::heap();
            let mut notes = vec![t("look.heap.admin").to_owned()];
            if read.is_none() {
                notes.push(t("look.heap.unknown").to_owned());
            }
            if let Some(a) = super::extra::asked() {
                notes.push(format!("\t{}", larp_core::i18n::format("look.heap.asked", &[&heap_name(Some(a))])));
            }
            (
                t("look.heap.label").to_owned(),
                t("look.heap.about").to_owned(),
                super::extra::HEAPS.iter().map(|&mb| (heap_name(Some(mb)), read == Some(Some(mb)))).collect(),
                notes,
            )
        }
        Some(&Item::Start(i)) => {
            let o = &super::extra::STARTS[i];
            let at = super::extra::current(s, i);
            let mut notes = if matches!(
                o.key,
                "display_mode"
                    | "graphics_preset"
                    | "ds_trigger_strength"
                    | "ds_lightbar"
                    | "haptics_gain"
            ) || o.key.starts_with("panel_")
                || (o.key == "ds_haptics" && crate::modules::gameinput::dualsense_haptics_live())
            {
                Vec::new()
            } else {
                vec![t("look.console.next").to_owned()]
            };
            if super::extra::fixed(i) {
                notes.push(larp_core::i18n::format("look.start.fixed_by", &[&o.first.unwrap_or("")]));
            }
            (
                if o.key == "low_vram" {
                    "Perfil de VRAM".to_owned()
                } else {
                    t(&format!("look.start.{}.label", o.key)).to_owned()
                },
                if o.key == "low_vram" {
                    "Ajusta el perfil de presupuesto interno de VRAM y streaming según la memoria de tu tarjeta gráfica.".to_owned()
                } else {
                    t(&format!("look.start.{}.about", o.key)).to_owned()
                },
                o.values.iter().enumerate().map(|(j, v)| (super::extra::name(v.1).to_owned(), j == at)).collect(),
                notes,
            )
        }
        Some(Item::See) => (
            t("look.see.label").to_owned(),
            t("look.see.about").to_owned(),
            menu::SEES.iter().map(|&v| (format!("{v} %"), v == menu::see(s))).collect(),
            Vec::new(),
        ),
        Some(Item::Console) => {
            let chosen = menu::series_s(s);
            let running = crate::console::current() == crate::console::Console::SeriesS;
            let mut notes = vec![t("look.console.next").to_owned()];
            if menu::console_fixed() {
                notes.push(t("look.console.cli").to_owned());
            }
            notes.push(format!("\t{}", larp_core::i18n::format("menu.status.this_run", &[&console_name(running)])));
            (
                t("look.console.label").to_owned(),
                t("look.console.about").to_owned(),
                vec![(console_words[0].clone(), !chosen), (console_words[1].clone(), chosen)],
                notes,
            )
        }
        Some(&Item::Opt(o)) => {
            let opt = &s.opts[o];
            // The default named for whose it is: the game's or the layer's.
            let layer = opt.def.target.layer_default().is_some();
            let short = larp_core::i18n::text(if layer { "menu.value.default" } else { "menu.value.title" });
            let shown = opt.display_text(None);
            let whose = t(if layer { "look.default.layer_name" } else { "look.default.title_name" });
            // "Default (Larp): DLSS ...", the value known after a colon.
            let detail = shown.strip_prefix(short).map(str::trim).and_then(|d| d.strip_prefix('(')).and_then(|d| d.strip_suffix(')'));
            let default_text = match detail {
                Some(d) if !d.is_empty() => format!("{whose}: {d}"),
                _ => whose.to_owned(),
            };
            let mut options = vec![(with_size(s, opt, None, default_text), opt.wanted.is_none())];
            options.extend((0..opt.def.choices.len()).map(|i| (with_size(s, opt, Some(i), opt.display_text(Some(i))), opt.wanted == Some(i))));
            let mut notes = Vec::new();
            if matches!(opt.def.key, "scaling_mode" | "upscaler_mode") {
                let (w, h) = output_size(s);
                notes.push(larp_core::i18n::format("look.res.output", &[&format!("{w} × {h}")]));
                if unused(s, opt) {
                    notes.push(t(if opt.def.key == "scaling_mode" { "look.res.unused_upscaler" } else { "look.res.needs_upscaler" }).to_owned());
                }
            }
            match (&opt.env, opt.def.env) {
                (Some((text, _)), Some(var)) => notes.push(larp_core::i18n::format("menu.effect.env", &[&var, text])),
                _ => {
                    let when = opt.when(s.live);
                    let soon = matches!(when, When::Now | When::Reset);
                    let running = if opt.wanted != opt.running && !soon {
                        larp_core::i18n::format("menu.status.this_run", &[&opt.display_text(opt.running)])
                    } else {
                        super::ours_status(opt.def.target)
                    };
                    // A line after a tab: plain help under the pink note, in white.
                    notes.push(format!("{}\t{running}", super::file::when_localized(when)));
                }
            }
            if opt.env.is_none() {
                // What the first value, the default, is.
                let key = if opt.def.target.layer_default().is_some() { "look.default.layer" } else { "look.default.title" };
                notes.push(format!("	{}", t(key)));
            }
            if s.manager.is_none() && opt.def.target.in_block() {
                notes.push(t("menu.status.no_hooks").to_owned());
            }
            (menu::setting_label(opt.def).to_owned(), menu::setting_about(opt.def).to_owned(), options, notes)
        }
        None => (String::new(), String::new(), Vec::new(), Vec::new()),
    };
    if tabs[tab]
        .sections
        .iter()
        .any(|s| s.title == "look.section.untested")
    {
        notes.push(format!("\t{}", t("menu.page_about.untested")));
    }
    let foot_note = match &s.menu.note {
        Some(note) => Some(note.clone()),
        None if pending_any => Some(t("look.pending_restart").to_owned()),
        None => None,
    };
    View {
        chinese,
        title: t("look.title").to_owned(),
        tabs: tabs.iter().map(|t_| upper(t(t_.name), chinese)).collect(),
        tab,
        lines,
        picked,
        help_title: upper(&help_title, chinese),
        help_text,
        options,
        choosing: s.menu.look.choosing,
        notes,
        foot_note,
        pad: s.menu.look.pad,
        ask_reset: s.menu.look.ask_reset,
        see: menu::see(s),
        text: text_size(s).2,
        words: Words {
            options: t("look.options").to_owned(),
            buttons: [
                (upper(t("look.foot.reset_all"), chinese), 'Y'),
                (upper(t("look.foot.reset_default"), chinese), 'X'),
                (upper(t("look.foot.switch_tab"), chinese), 'T'),
                (upper(t("look.foot.select"), chinese), 'A'),
                (upper(t("look.foot.back"), chinese), 'B'),
            ],
            reset_title: upper(t("look.reset.title"), chinese),
            reset_text: t("look.reset.text").to_owned(),
            yes: upper(t("look.reset.yes"), chinese),
            no: upper(t("look.reset.no"), chinese),
        },
    }
}

fn opt_of<'a>(s: &'a State, key: &str) -> Option<&'a super::Opt> {
    s.opts.iter().find(|o| o.def.key == key)
}

/// The value an option has in the file (the environment's first), if any.
fn value_of(opt: &super::Opt) -> Option<f64> {
    match &opt.env {
        Some((_, v)) => Some(*v),
        None => opt.wanted.map(|i| opt.def.choices[i].value),
    }
}

/// The output size chosen (at the next start), else the console's default.
fn output_size(s: &State) -> (u32, u32) {
    match opt_of(s, "resolution").and_then(value_of) {
        Some(v) => larp_game::settings::size_of(v),
        None if crate::console::current() == crate::console::Console::SeriesS => (1920, 1080),
        None => (3840, 2160),
    }
}

/// Whether DLSS or FSR upscales (the default is the layer's DLSS or FSR).
fn upscaler_on(s: &State) -> bool {
    opt_of(s, "upscaler")
        .and_then(value_of)
        .is_none_or(|v| v != 0.0)
}

/// Whether the option does nothing as the others stand.
fn unused(s: &State, opt: &super::Opt) -> bool {
    match opt.def.key {
        "scaling_mode" => upscaler_on(s),
        "upscaler_mode" => !upscaler_on(s),
        _ => false,
    }
}

/// The render size of a value of the render scale or of the upscaler's mode,
/// after its name: "2/3 · 1280 × 720".
fn with_size(s: &State, opt: &super::Opt, pick: Option<usize>, text: String) -> String {
    let (w, h) = output_size(s);
    let size = match opt.def.key {
        "scaling_mode" => {
            let i = match pick {
                Some(i) => Some(i),
                None => opt.title.map(|v| v as usize),
            };
            i.and_then(|i| opt.def.choices.get(i)).and_then(|c| {
                let (a, b) = c.text.split_once('/')?;
                let (a, b): (f64, f64) = (a.parse().ok()?, b.parse().ok()?);
                Some((
                    (w as f64 * a / b).round() as u32,
                    (h as f64 * a / b).round() as u32,
                ))
            })
        }
        "upscaler_mode" => {
            let r = match &opt.env {
                Some((_, v)) => *v,
                None => pick.map_or(0.5, |i| opt.def.choices[i].value),
            };
            let side = |x: u32| (((x as f64 * r) / 16.0).round() as u32 * 16).max(16);
            Some((side(w), side(h)))
        }
        _ => None,
    };
    match size {
        Some((a, b)) => format!("{text} · {a} × {b}"),
        None => text,
    }
}

/// Shows the menu as it stands in the new look, from the next present on.
/// False if it cannot be (the caller shows the classic panel).
pub(super) fn show(s: &State) -> bool {
    if s.opts.is_empty() {
        return false;
    }
    let v = view(s);
    // A first painting here, small, tells whether GDI paints at all.
    if paint(&v, 320, 180).is_none() {
        return false;
    }
    larp_gpu::overlay::show_painted(Arc::new(move |w, h| paint(&v, w, h)));
    true
}

// ---------------------------------------------------------------- painting

type Rgb = (u8, u8, u8);

// VICE-CORE v2.0.4 — Left-Rail + Full-Width Rows + Status Badges + Bottom Inspector
const PLUM_TL: Rgb = (0x08, 0x0B, 0x14);
const PLUM_BL: Rgb = (0x05, 0x07, 0x0E);
const PLUM_TR: Rgb = (0x0E, 0x16, 0x26);
const PLUM_BR: Rgb = (0x0A, 0x12, 0x1F);
const CARD_BG: Rgb = (0x0D, 0x13, 0x21);
const CARD_ROW: Rgb = (0x12, 0x19, 0x2A);
const CARD_SEL: Rgb = (0x10, 0x29, 0x34);
const BORDER_SUBTLE: Rgb = (0x24, 0x33, 0x4E);
const WHITE: Rgb = (0xF6, 0xF9, 0xFF);
const IVORY: Rgb = (0xDF, 0xE8, 0xF5);
const LILAC: Rgb = (0x00, 0xE5, 0xC8);
const MINT: Rgb = (0x10, 0xE8, 0x9A);
const GOLD: Rgb = (0xFF, 0xBE, 0x4C);
const INK: Rgb = (0x06, 0x0A, 0x12);
const PINK: Rgb = (0xFF, 0x5E, 0x62);
const DIM: Rgb = (0x85, 0x97, 0xB5);

const TITLE_FACE: &str = "Bahnschrift SemiBold Condensed";
const HEAD_FACE: &str = "Bahnschrift SemiBold Condensed";
const BODY_FACE: &str = "Verdana";
const CHINESE_FACE: &str = "Microsoft YaHei UI";

#[repr(C)]
struct BitmapInfoHeader {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bit_count: u16,
    compression: u32,
    size_image: u32,
    x_pels_per_meter: i32,
    y_pels_per_meter: i32,
    clr_used: u32,
    clr_important: u32,
}

#[repr(C)]
struct BitmapInfo {
    header: BitmapInfoHeader,
    colors: [u32; 1],
}

#[repr(C)]
struct GdiSize {
    cx: i32,
    cy: i32,
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateCompatibleDC(hdc: *mut c_void) -> *mut c_void;
    fn DeleteDC(hdc: *mut c_void) -> i32;
    fn CreateDIBSection(
        hdc: *mut c_void,
        info: *const BitmapInfo,
        usage: u32,
        bits: *mut *mut c_void,
        section: *mut c_void,
        offset: u32,
    ) -> *mut c_void;
    fn SelectObject(hdc: *mut c_void, object: *mut c_void) -> *mut c_void;
    fn DeleteObject(object: *mut c_void) -> i32;
    #[allow(clippy::too_many_arguments)]
    fn CreateFontW(
        height: i32,
        width: i32,
        escapement: i32,
        orientation: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strikeout: u32,
        charset: u32,
        out_precision: u32,
        clip_precision: u32,
        quality: u32,
        pitch_and_family: u32,
        face: *const u16,
    ) -> *mut c_void;
    fn SetBkMode(hdc: *mut c_void, mode: i32) -> i32;
    fn SetTextColor(hdc: *mut c_void, color: u32) -> u32;
    fn TextOutW(hdc: *mut c_void, x: i32, y: i32, text: *const u16, count: i32) -> i32;
    fn GetTextExtentPoint32W(
        hdc: *mut c_void,
        text: *const u16,
        count: i32,
        size: *mut GdiSize,
    ) -> i32;
    fn GdiFlush() -> i32;
}

const TRANSPARENT: i32 = 1;
const ANTIALIASED_QUALITY: u32 = 4;
const DEFAULT_CHARSET: u32 = 1;

type Font = (&'static str, u32, i32);

/// A DIB section to paint on: shapes into its pixels, text with GDI as it
/// comes (GDI leaves the alpha byte of the pixels it touched at 0, which
/// [`Canvas::finish`] makes solid).
struct Canvas {
    dc: *mut c_void,
    bitmap: *mut c_void,
    old: *mut c_void,
    bits: *mut u8,
    w: i32,
    h: i32,
    fonts: HashMap<Font, *mut c_void>,
    widths: HashMap<(Font, String), f32>,
    pending_texts: Vec<(f32, f32, String, Font, Rgb)>,
    gdi_dirty: bool,
    chinese: bool,
}

impl Canvas {
    fn new(w: u32, h: u32, chinese: bool) -> Option<Canvas> {
        let info = BitmapInfo {
            header: BitmapInfoHeader {
                size: size_of::<BitmapInfoHeader>() as u32,
                width: w as i32,
                height: -(h as i32),
                planes: 1,
                bit_count: 32,
                compression: 0,
                size_image: 0,
                x_pels_per_meter: 0,
                y_pels_per_meter: 0,
                clr_used: 0,
                clr_important: 0,
            },
            colors: [0],
        };
        // SAFETY: a DC and a DIB section of our own, released in `drop`.
        unsafe {
            let dc = CreateCompatibleDC(std::ptr::null_mut());
            if dc.is_null() {
                return None;
            }
            let mut bits: *mut c_void = std::ptr::null_mut();
            let bitmap = CreateDIBSection(dc, &info, 0, &mut bits, std::ptr::null_mut(), 0);
            if bitmap.is_null() || bits.is_null() {
                DeleteDC(dc);
                return None;
            }
            let old = SelectObject(dc, bitmap);
            SetBkMode(dc, TRANSPARENT);
            Some(Canvas {
                dc,
                bitmap,
                old,
                bits: bits.cast(),
                w: w as i32,
                h: h as i32,
                fonts: HashMap::new(),
                widths: HashMap::new(),
                pending_texts: Vec::with_capacity(96),
                gdi_dirty: false,
                chinese,
            })
        }
    }

    fn px(&mut self) -> &mut [u8] {
        // SAFETY: only flush GDI if text was actually drawn since last pixel access!
        unsafe {
            if self.gdi_dirty {
                GdiFlush();
                self.gdi_dirty = false;
            }
            std::slice::from_raw_parts_mut(self.bits, (self.w * self.h * 4) as usize)
        }
    }

    fn font(&mut self, (face, px, weight): Font) -> *mut c_void {
        let face = if self.chinese { CHINESE_FACE } else { face };
        *self.fonts.entry((face, px, weight)).or_insert_with(|| {
            let name: Vec<u16> = face.encode_utf16().chain([0]).collect();
            // SAFETY: a font of our own, deleted in `drop`.
            unsafe {
                CreateFontW(
                    -(px as i32),
                    0,
                    0,
                    0,
                    weight,
                    0,
                    0,
                    0,
                    DEFAULT_CHARSET,
                    0,
                    0,
                    ANTIALIASED_QUALITY,
                    0,
                    name.as_ptr(),
                )
            }
        })
    }

    fn width(&mut self, text: &str, font: Font) -> f32 {
        if let Some(&cached) = self.widths.get(&(font, text.to_owned())) {
            return cached;
        }
        let f = self.font(font);
        let wide: Vec<u16> = text.encode_utf16().collect();
        let mut size = GdiSize { cx: 0, cy: 0 };
        // SAFETY: our DC and font; the text and size are ours.
        unsafe {
            SelectObject(self.dc, f);
            GetTextExtentPoint32W(self.dc, wide.as_ptr(), wide.len() as i32, &mut size);
        }
        let w = size.cx as f32;
        if self.widths.len() < 4096 {
            self.widths.insert((font, text.to_owned()), w);
        }
        w
    }

    /// Queues text at `x` with its middle at `mid` so ALL GDI `TextOutW` calls execute in
    /// one single batch at the end of `paint()` with ZERO mid-frame `GdiFlush()` stalls!
    fn text(&mut self, x: f32, mid: f32, text: &str, font: Font, rgb: Rgb) {
        self.pending_texts.push((x, mid, text.to_owned(), font, rgb));
    }

    /// Executes all queued GDI text draws in one contiguous batch and marks `gdi_dirty`.
    fn flush_texts(&mut self) {
        if self.pending_texts.is_empty() {
            return;
        }
        let batch = std::mem::take(&mut self.pending_texts);
        let mut last_font: Option<Font> = None;
        for (x, mid, text, font, (r, g, b)) in batch {
            if last_font != Some(font) {
                let f = self.font(font);
                unsafe { SelectObject(self.dc, f) };
                last_font = Some(font);
            }
            let wide: Vec<u16> = text.encode_utf16().collect();
            let top = mid - font.1 as f32 * if font.0 == BODY_FACE { 0.70 } else { 0.62 };
            // SAFETY: our DC and selected font; the text buffer is valid.
            unsafe {
                SetTextColor(
                    self.dc,
                    u32::from(r) | u32::from(g) << 8 | u32::from(b) << 16,
                );
                TextOutW(
                    self.dc,
                    x.round() as i32,
                    top.round() as i32,
                    wide.as_ptr(),
                    wide.len() as i32,
                );
            }
        }
        self.gdi_dirty = true;
    }

    fn text_right(&mut self, right: f32, mid: f32, text: &str, font: Font, rgb: Rgb) {
        let w = self.width(text, font);
        self.text(right - w, mid, text, font, rgb);
    }

    /// `text` cut with "…" to fit `room`.
    fn fitted(&mut self, text: &str, font: Font, room: f32) -> String {
        if self.width(text, font) <= room {
            return text.to_owned();
        }
        let chars: Vec<char> = text.chars().collect();
        for n in (0..chars.len()).rev() {
            let cut = chars[..n].iter().collect::<String>().trim_end().to_owned() + "…";
            if self.width(&cut, font) <= room {
                return cut;
            }
        }
        String::new()
    }

    /// `text` broken into lines no wider than `room`.
    fn wrap(&mut self, text: &str, font: Font, room: f32) -> Vec<String> {
        let mut lines = Vec::new();
        let mut line = String::new();
        let cjk = text.chars().any(|c| larp_core::i18n::char_width(c) > 1);
        let pieces: Vec<String> = if cjk {
            text.chars().map(String::from).collect()
        } else {
            text.split_whitespace().map(|w| format!("{w} ")).collect()
        };
        for p in pieces {
            let next = format!("{line}{p}");
            if !line.is_empty() && self.width(next.trim_end(), font) > room {
                lines.push(line.trim_end().to_owned());
                line = p;
            } else {
                line = next;
            }
        }
        if !line.trim().is_empty() {
            lines.push(line.trim_end().to_owned());
        }
        lines
    }

    /// `rgb` over pixel `(x, y)` by `a`; `solid`: the pixel becomes as solid as that much of it.
    fn put(px: &mut [u8], w: i32, h: i32, x: i32, y: i32, (r, g, b): Rgb, a: f32, solid: bool) {
        if x < 0 || y < 0 || x >= w || y >= h || a <= 0.0 {
            return;
        }
        let a = a.min(1.0);
        let i = (y * w + x) as usize * 4;
        let p = &mut px[i..i + 4];
        p[0] = mix(p[0], b, a);
        p[1] = mix(p[1], g, a);
        p[2] = mix(p[2], r, a);
        if solid {
            let old = if p[3] == 0 { 255.0 } else { f32::from(p[3]) };
            p[3] = (old + (255.0 - old) * a).round().clamp(1.0, 255.0) as u8;
        }
    }

    fn rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, rgb: Rgb, a: f32, solid: bool) {
        let (w, h) = (self.w, self.h);
        let px = self.px();
        for y in (y0.floor() as i32).max(0)..(y1.ceil() as i32).min(h) {
            let cy = (y1.min(y as f32 + 1.0) - y0.max(y as f32)).clamp(0.0, 1.0);
            for x in (x0.floor() as i32).max(0)..(x1.ceil() as i32).min(w) {
                let cx = (x1.min(x as f32 + 1.0) - x0.max(x as f32)).clamp(0.0, 1.0);
                Self::put(px, w, h, x, y, rgb, a * cx * cy, solid);
            }
        }
    }

    fn gradient(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, left: Rgb, right: Rgb) {
        let (w, h) = (self.w, self.h);
        let px = self.px();
        let span = (x1 - x0).max(1.0);
        for x in (x0.floor() as i32).max(0)..(x1.ceil() as i32).min(w) {
            let t = ((x as f32 + 0.5 - x0) / span).clamp(0.0, 1.0);
            let cx = (x1.min(x as f32 + 1.0) - x0.max(x as f32)).clamp(0.0, 1.0);
            let c = mix_rgb(left, right, t);
            for y in (y0.floor() as i32).max(0)..(y1.ceil() as i32).min(h) {
                let cy = (y1.min(y as f32 + 1.0) - y0.max(y as f32)).clamp(0.0, 1.0);
                Self::put(px, w, h, x, y, c, cx * cy, true);
            }
        }
    }

    fn outline(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, t: f32, rgb: Rgb, a: f32) {
        self.rect(x0, y0, x1, y0 + t, rgb, a, true);
        self.rect(x0, y1 - t, x1, y1, rgb, a, true);
        self.rect(x0, y0 + t, x0 + t, y1 - t, rgb, a, true);
        self.rect(x1 - t, y0 + t, x1, y1 - t, rgb, a, true);
    }

    /// Ultra-fast anti-aliased rounded rectangle fill: uses integer-blended span fills
    /// for 98% of pixels and only evaluates corner arcs on the 4 tiny `r x r` corners
    /// (~100x faster than full-box SDF `shape()`).
    #[allow(clippy::too_many_arguments)]
    fn fill_rounded_fast(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, r: f32, (cr, cg, cb): Rgb, a: f32, solid: bool) {
        let (w, h) = (self.w, self.h);
        let px = self.px();
        let r = r.min((x1 - x0) * 0.5).min((y1 - y0) * 0.5).max(0.0);
        let ix0 = (x0.floor() as i32).max(0);
        let iy0 = (y0.floor() as i32).max(0);
        let ix1 = (x1.ceil() as i32).min(w);
        let iy1 = (y1.ceil() as i32).min(h);
        if ix0 >= ix1 || iy0 >= iy1 || a <= 0.0 {
            return;
        }
        let a_clamped = a.clamp(0.0, 1.0);
        let a256 = (a_clamped * 256.0).round() as u32;
        let inv256 = 256u32.saturating_sub(a256);
        let (rb, rg, rr) = (u32::from(cb) * a256, u32::from(cg) * a256, u32::from(cr) * a256);

        let top_end = ((y0 + r).ceil() as i32).clamp(iy0, iy1);
        let bot_start = ((y1 - r).floor() as i32).clamp(top_end, iy1);
        let left_end = ((x0 + r).ceil() as i32).clamp(ix0, ix1);
        let right_start = ((x1 - r).floor() as i32).clamp(left_end, ix1);

        let blend_span = |px: &mut [u8], y: i32, sx0: i32, sx1: i32| {
            if sx0 >= sx1 {
                return;
            }
            let row = (y * w) as usize;
            if a256 >= 256 && solid {
                for x in sx0..sx1 {
                    let i = (row + x as usize) * 4;
                    px[i] = cb;
                    px[i + 1] = cg;
                    px[i + 2] = cr;
                    px[i + 3] = 255;
                }
            } else {
                for x in sx0..sx1 {
                    let i = (row + x as usize) * 4;
                    px[i] = ((u32::from(px[i]) * inv256 + rb) >> 8) as u8;
                    px[i + 1] = ((u32::from(px[i + 1]) * inv256 + rg) >> 8) as u8;
                    px[i + 2] = ((u32::from(px[i + 2]) * inv256 + rr) >> 8) as u8;
                    if solid {
                        let old = if px[i + 3] == 0 { 255u32 } else { u32::from(px[i + 3]) };
                        px[i + 3] = (old + (((255 - old) * a256) >> 8)).clamp(1, 255) as u8;
                    }
                }
            }
        };

        // Fast middle body (zero sqrt!)
        for y in top_end..bot_start {
            blend_span(px, y, ix0, ix1);
        }

        // Top & bottom bands: fast center span + 4 tiny corner quadrants
        let corners = [
            (iy0..top_end, y0 + r),
            (bot_start..iy1, y1 - r),
        ];
        for (yrange, cy) in corners {
            for y in yrange {
                blend_span(px, y, left_end, right_start);
                let dy = (y as f32 + 0.5 - cy).abs();
                for x in ix0..left_end {
                    let dx = (x0 + r) - (x as f32 + 0.5);
                    let dist = (dx * dx + dy * dy).sqrt() - r;
                    let cov = (0.5 - dist).clamp(0.0, 1.0);
                    if cov > 0.0 {
                        Self::put(px, w, h, x, y, (cr, cg, cb), a_clamped * cov, solid);
                    }
                }
                for x in right_start..ix1 {
                    let dx = (x as f32 + 0.5) - (x1 - r);
                    let dist = (dx * dx + dy * dy).sqrt() - r;
                    let cov = (0.5 - dist).clamp(0.0, 1.0);
                    if cov > 0.0 {
                        Self::put(px, w, h, x, y, (cr, cg, cb), a_clamped * cov, solid);
                    }
                }
            }
        }
    }

    /// Ultra-fast rounded border stroke: only touches the 4 thin edges and 4 corner arcs.
    #[allow(clippy::too_many_arguments)]
    fn stroke_rounded_fast(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, r: f32, thick: f32, rgb: Rgb, a: f32) {
        let r = r.min((x1 - x0) * 0.5).min((y1 - y0) * 0.5).max(0.0);
        let t = thick.max(1.0);
        // 4 straight edge segments
        self.rect(x0 + r, y0, x1 - r, y0 + t, rgb, a, false);
        self.rect(x0 + r, y1 - t, x1 - r, y1, rgb, a, false);
        self.rect(x0, y0 + r, x0 + t, y1 - r, rgb, a, false);
        self.rect(x1 - t, y0 + r, x1, y1 - r, rgb, a, false);
        // 4 tiny corner arcs only
        let (w, h) = (self.w, self.h);
        let px = self.px();
        let half_t = t * 0.5;
        let corner_defs = [
            (x0 + r, y0 + r, (x0.floor() as i32).max(0)..((x0 + r).ceil() as i32).min(w), (y0.floor() as i32).max(0)..((y0 + r).ceil() as i32).min(h)),
            (x1 - r, y0 + r, ((x1 - r).floor() as i32).max(0)..(x1.ceil() as i32).min(w), (y0.floor() as i32).max(0)..((y0 + r).ceil() as i32).min(h)),
            (x0 + r, y1 - r, (x0.floor() as i32).max(0)..((x0 + r).ceil() as i32).min(w), ((y1 - r).floor() as i32).max(0)..(y1.ceil() as i32).min(h)),
            (x1 - r, y1 - r, ((x1 - r).floor() as i32).max(0)..(x1.ceil() as i32).min(w), ((y1 - r).floor() as i32).max(0)..(y1.ceil() as i32).min(h)),
        ];
        for (cx, cy, xr, yr) in corner_defs {
            for y in yr {
                let dy = y as f32 + 0.5 - cy;
                for x in xr.clone() {
                    let dx = x as f32 + 0.5 - cx;
                    let dist = ((dx * dx + dy * dy).sqrt() - (r - half_t)).abs();
                    let cov = (half_t - dist + 0.5).clamp(0.0, 1.0);
                    if cov > 0.0 {
                        Self::put(px, w, h, x, y, rgb, a * cov, false);
                    }
                }
            }
        }
    }

    /// A shape by its signed distance (negative inside) over its box, smoothed at the edge.
    fn shape(
        &mut self,
        (x0, y0, x1, y1): (f32, f32, f32, f32),
        rgb: Rgb,
        a: f32,
        solid: bool,
        d: impl Fn(f32, f32) -> f32,
    ) {
        let (w, h) = (self.w, self.h);
        let px = self.px();
        for y in (y0.floor() as i32 - 1).max(0)..(y1.ceil() as i32 + 1).min(h) {
            for x in (x0.floor() as i32 - 1).max(0)..(x1.ceil() as i32 + 1).min(w) {
                let cover = (0.5 - d(x as f32 + 0.5, y as f32 + 0.5)).clamp(0.0, 1.0);
                if cover > 0.0 {
                    Self::put(px, w, h, x, y, rgb, a * cover, solid);
                }
            }
        }
    }

    fn capsule(&mut self, x: f32, y: f32, w: f32, h: f32, rgb: Rgb) {
        let r = h / 2.0;
        let (ax, bx, cy) = (x + r, x + w - r, y + r);
        self.shape((x, y, x + w, y + h), rgb, 1.0, true, |px, py| {
            let qx = px.clamp(ax, bx);
            ((px - qx).powi(2) + (py - cy).powi(2)).sqrt() - r
        });
    }

    fn disc(&mut self, cx: f32, cy: f32, r: f32, rgb: Rgb) {
        self.shape(
            (cx - r, cy - r, cx + r, cy + r),
            rgb,
            1.0,
            true,
            |px, py| ((px - cx).powi(2) + (py - cy).powi(2)).sqrt() - r,
        );
    }

    fn ring(&mut self, cx: f32, cy: f32, r: f32, t: f32, rgb: Rgb) {
        self.shape(
            (cx - r - t, cy - r - t, cx + r + t, cy + r + t),
            rgb,
            1.0,
            true,
            |px, py| (((px - cx).powi(2) + (py - cy).powi(2)).sqrt() - r).abs() - t / 2.0,
        );
    }

    fn line(&mut self, (ax, ay): (f32, f32), (bx, by): (f32, f32), t: f32, rgb: Rgb) {
        let (dx, dy) = (bx - ax, by - ay);
        let len2 = (dx * dx + dy * dy).max(1e-6);
        let r = t / 2.0;
        let b = (
            ax.min(bx) - r,
            ay.min(by) - r,
            ax.max(bx) + r,
            ay.max(by) + r,
        );
        self.shape(b, rgb, 1.0, true, |px, py| {
            let s = (((px - ax) * dx + (py - ay) * dy) / len2).clamp(0.0, 1.0);
            ((px - ax - s * dx).powi(2) + (py - ay - s * dy).powi(2)).sqrt() - r
        });
    }

    /// A chevron pointing left or right, its middle at `(x, y)`, `h` high.
    fn chevron(&mut self, x: f32, y: f32, h: f32, right: bool, rgb: Rgb) {
        let w = h * 0.45 * if right { 1.0 } else { -1.0 };
        let t = (h * 0.13).max(1.4);
        self.line((x - w / 2.0, y - h / 2.0), (x + w / 2.0, y), t, rgb);
        self.line((x + w / 2.0, y), (x - w / 2.0, y + h / 2.0), t, rgb);
    }

    /// The picture as RGBA (reusable — does NOT drop the GDI DC, DIB, or fonts!).
    /// Outer pixels outside the rounded corners have alpha=1 (marker for transparent),
    /// while GDI's letters leave alpha=0 and are promoted to opaque 255.
    fn snapshot_rgba(&mut self) -> Vec<[u8; 4]> {
        self.flush_texts();
        let raw = self.px();
        let mut out = Vec::with_capacity(raw.len() / 4);
        for p in raw.chunks_exact(4) {
            let a = match p[3] {
                0 => 255,
                1 => 0,
                v => v,
            };
            out.push([p[2], p[1], p[0], a]);
        }
        out
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: objects created by `new` and `font`, deselected before deletion.
        unsafe {
            SelectObject(self.dc, self.old);
            for &f in self.fonts.values() {
                DeleteObject(f);
            }
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

fn mix(a: u8, b: u8, t: f32) -> u8 {
    (f32::from(a) + (f32::from(b) - f32::from(a)) * t)
        .round()
        .clamp(0.0, 255.0) as u8
}

fn mix_rgb(a: Rgb, b: Rgb, t: f32) -> Rgb {
    (mix(a.0, b.0, t), mix(a.1, b.1, t), mix(a.2, b.2, t))
}

/// The reference's measures scaled into the picture: `k` reference pixels to one, and the
/// 16:9 area's corner.
#[derive(Clone, Copy)]
struct Geo {
    k: f32,
    ox: f32,
    oy: f32,
    /// The text's own scale ([`TEXTS`]).
    text: f32,
}

impl Geo {
    fn x(&self, v: f32) -> f32 {
        self.ox + v * self.k
    }
    fn y(&self, v: f32) -> f32 {
        self.oy + v * self.k
    }
    fn s(&self, v: f32) -> f32 {
        v * self.k
    }
    fn px(&self, v: f32) -> u32 {
        (v * self.k * self.text).round().max(8.0) as u32
    }
}

/// A row's control at the right of the list, its middle at `mid`.
#[allow(clippy::too_many_arguments)]
fn draw_control(
    c: &mut Canvas,
    geo: Geo,
    control: Control,
    value: &str,
    values: &[String],
    mid: f32,
    arrow_right: f32,
    picked: bool,
    dim: bool,
    font: Font,
    label_end: f32,
    yes_no: (&str, &str),
) {
    let ink = if picked {
        LILAC
    } else if dim {
        DIM
    } else {
        WHITE
    };
    let chevron_h = geo.s(17.0);
    match control {
        Control::Switch(on) => {
            // The word, then the switch at the right.
            let (x, wd, ht) = (geo.x(875.0), geo.s(61.0), geo.s(28.0));
            let track = if on {
                LILAC
            } else if picked {
                (0x36, 0x48, 0x62)
            } else {
                (0x8F, 0x7B, 0x96)
            };
            c.capsule(x, mid - ht / 2.0, wd, ht, track);
            let r = ht / 2.0 - geo.s(3.0);
            let cx = if on { x + wd - ht / 2.0 } else { x + ht / 2.0 };
            c.disc(cx, mid, r, IVORY);
            c.text_right(
                geo.x(855.0),
                mid,
                if on { yes_no.0 } else { yes_no.1 },
                font,
                ink,
            );
        }
        Control::Choice => {
            // As Darner's: the value, its place in the list ("1 / 4"), then both arrows at the right.
            let left = geo.x(arrow_right - 36.0);
            let right = geo.x(arrow_right);
            let at = values.iter().position(|v| v == value);
            let mut end = geo.x(855.0);
            if let (Some(i), true) = (at, values.len() > 1) {
                let count = format!("{}  /  {}", i + 1, values.len());
                c.text_right(end, mid, &count, font, ink);
                end -= c.width(&count, font) + geo.s(26.0);
            }
            let room = (end - label_end - geo.s(40.0)).max(geo.s(200.0));
            let shown = c.fitted(value, font, room);
            c.text_right(end, mid, &shown, font, ink);
            if values.len() > 1 {
                c.chevron(left, mid, chevron_h, false, ink);
                c.chevron(right, mid, chevron_h, true, ink);
            }
        }
    }
}

/// A button's word and its key at the foot, ending at `right`. Where it begins.
#[allow(clippy::too_many_arguments)]
fn foot_button(
    c: &mut Canvas,
    geo: Geo,
    right: f32,
    mid: f32,
    word: &str,
    key: char,
    pad: bool,
    px: u32,
) -> f32 {
    let r = geo.s(17.0) * geo.text;
    let gap = geo.s(14.0) * geo.text;
    let key_font = (HEAD_FACE, geo.px(19.0), 400);
    let boxed = |c: &mut Canvas, k: &str| {
        let kw = c.width(k, key_font);
        let key_w = kw + geo.s(22.0);
        c.outline(
            right - key_w,
            mid - r,
            right,
            mid + r,
            geo.s(2.0).max(1.0),
            WHITE,
            1.0,
        );
        c.text(right - key_w + geo.s(11.0), mid, k, key_font, WHITE);
        key_w
    };
    let key_w = if key == 'T' {
        boxed(c, if pad { "LB / RB" } else { "Q / E" })
    } else if pad {
        let cx = right - r;
        c.ring(cx, mid, r - geo.s(1.0), geo.s(2.2), WHITE);
        let k = key.to_string();
        let kf = (HEAD_FACE, geo.px(22.0), 400);
        let kw = c.width(&k, kf);
        c.text(cx - kw / 2.0, mid, &k, kf, WHITE);
        2.0 * r
    } else {
        boxed(
            c,
            match key {
                'A' => "ENTER",
                'X' => "SPACE",
                'Y' => "F",
                _ => "ESC",
            },
        )
    };
    let font = (HEAD_FACE, px, 400);
    let ww = c.width(word, font);
    let x = right - key_w - gap - ww;
    c.text(x, mid, word, font, WHITE);
    x
}

// ---------------------------------------------------------------- mouse hit-testing

#[derive(Default)]
struct HitLayout {
    tabs: Vec<(usize, [f32; 4])>,
    /// (row_index_in_tab, [x0, y0, x1, y1], left_arrow_x, right_arrow_x)
    rows: Vec<(usize, [f32; 4], f32, f32)>,
    /// (choice_index, [x0, y0, x1, y1])
    choices: Vec<(usize, [f32; 4])>,
    /// Optional clickable/draggable scrollbar track: ([x0, y0, x1, y1], max_scroll_px)
    scrollbar: Option<([f32; 4], f32)>,
    /// Clickable top-right close button '×'
    close_btn: [f32; 4],
    modal: [f32; 4],
}

static HIT_LAYOUT: std::sync::Mutex<HitLayout> = std::sync::Mutex::new(HitLayout {
    tabs: Vec::new(),
    rows: Vec::new(),
    choices: Vec::new(),
    scrollbar: None,
    close_btn: [0.0; 4],
    modal: [0.0; 4],
});

static MOUSE_BTN_STATE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
static SCROLL_DRAGGING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Independent viewport scroll offset (in 1920x1080 reference px) for smooth wheel & scrollbar scrolling.
static VIEW_SCROLL_PX: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
/// Tracks last (tab, picked) so keyboard Up/Down auto-scrolls while wheel/scrollbar scrolls freely.
static LAST_NAV_STATE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(u64::MAX);
static WHEEL_V_ACCUM: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
static WHEEL_H_ACCUM: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

pub(super) fn add_wheel_delta(delta: i32, horizontal: bool) {
    if horizontal {
        WHEEL_H_ACCUM.fetch_add(delta, std::sync::atomic::Ordering::AcqRel);
    } else {
        WHEEL_V_ACCUM.fetch_add(delta, std::sync::atomic::Ordering::AcqRel);
    }
}

fn take_wheel_steps(accum: &std::sync::atomic::AtomicI32) -> i32 {
    const STEP: i32 = 120;
    let raw = accum.swap(0, std::sync::atomic::Ordering::AcqRel);
    let steps = raw / STEP;
    let rem = raw % STEP;
    if rem != 0 {
        accum.fetch_add(rem, std::sync::atomic::Ordering::AcqRel);
    }
    steps
}

#[inline]
fn hit_contains(r: [f32; 4], x: f32, y: f32) -> bool {
    x >= r[0] && x <= r[2] && y >= r[1] && y <= r[3]
}

/// Polls Windows mouse clicks against the centered F10 modal's last painted hit-rects.
/// Returns `true` if the menu state changed and should be repainted.
pub(super) fn poll_mouse(s: &mut State) -> bool {
    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }
    #[repr(C)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetForegroundWindow() -> *mut c_void;
        fn GetWindowThreadProcessId(hwnd: *mut c_void, pid: *mut u32) -> u32;
        fn GetClientRect(hwnd: *mut c_void, rect: *mut Rect) -> i32;
        fn GetCursorPos(pt: *mut Point) -> i32;
        fn ScreenToClient(hwnd: *mut c_void, pt: *mut Point) -> i32;
        fn GetAsyncKeyState(vkey: i32) -> i16;
    }

    let mut pid = 0u32;
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.is_null() {
        return false;
    }
    unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    if pid != std::process::id() {
        return false;
    }

    let l_down = unsafe { GetAsyncKeyState(0x01) as u16 & 0x8000 != 0 };
    let r_down = unsafe { GetAsyncKeyState(0x02) as u16 & 0x8000 != 0 };
    let shift_down = unsafe { GetAsyncKeyState(0x10) as u16 & 0x8000 != 0 };
    let cur_bits = u8::from(l_down) | (u8::from(r_down) << 1);
    let prev_bits = MOUSE_BTN_STATE.swap(cur_bits, std::sync::atomic::Ordering::AcqRel);
    let l_click = l_down && (prev_bits & 1 == 0);
    let r_click = r_down && (prev_bits & 2 == 0);
    if !l_down {
        SCROLL_DRAGGING.store(false, std::sync::atomic::Ordering::Relaxed);
    }
    let dragging = l_down && SCROLL_DRAGGING.load(std::sync::atomic::Ordering::Relaxed);
    let v_steps = take_wheel_steps(&WHEEL_V_ACCUM);
    let h_steps = take_wheel_steps(&WHEEL_H_ACCUM);
    if !l_click && !r_click && !dragging && v_steps == 0 && h_steps == 0 {
        return false;
    }

    let mut rc = Rect { left: 0, top: 0, right: 0, bottom: 0 };
    let mut pt = Point { x: 0, y: 0 };
    let have_pos = unsafe { GetClientRect(hwnd, &mut rc) } != 0
        && unsafe { GetCursorPos(&mut pt) } != 0
        && unsafe { ScreenToClient(hwnd, &mut pt) } != 0;
    let cw = (rc.right - rc.left).max(1) as f32;
    let ch = (rc.bottom - rc.top).max(1) as f32;
    let nx = (pt.x as f32 / cw).clamp(0.0, 1.0);
    let ny = (pt.y as f32 / ch).clamp(0.0, 1.0);

    // Handle mouse wheel scrolling: scrolls the entire viewport smoothly WITHOUT changing selection!
    // (Shift + wheel or horizontal wheel changes the selected option's value.)
    if v_steps != 0 || h_steps != 0 {
        let max_scroll = HIT_LAYOUT
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .scrollbar
            .map_or(0.0, |(_, m)| m);
        if v_steps != 0 {
            if shift_down {
                for _ in 0..v_steps.unsigned_abs().min(8) {
                    act_on(s, if v_steps > 0 { RIGHT } else { LEFT });
                }
            } else if max_scroll > 0.5 {
                let cur = VIEW_SCROLL_PX.load(std::sync::atomic::Ordering::Relaxed);
                let next = (cur - v_steps * 128).clamp(0, max_scroll.ceil() as i32);
                VIEW_SCROLL_PX.store(next, std::sync::atomic::Ordering::Relaxed);
            }
        }
        for _ in 0..h_steps.unsigned_abs().min(8) {
            act_on(s, if h_steps > 0 { RIGHT } else { LEFT });
        }
        if !l_click && !r_click {
            return true;
        }
    }

    if r_click {
        if s.menu.look.choosing.is_some() || s.menu.look.ask_reset {
            act_on(s, BACK);
        } else {
            menu::close(s);
        }
        return true;
    }

    if !have_pos {
        return false;
    }

    let hit = HIT_LAYOUT.lock().unwrap_or_else(|e| e.into_inner());
    let tabs_hit = hit.tabs.clone();
    let rows_hit = hit.rows.clone();
    let choices_hit = hit.choices.clone();
    let scrollbar_hit = hit.scrollbar;
    let close_btn = hit.close_btn;
    let modal_rect = hit.modal;
    drop(hit);

    // 0a. Clicking the top-right '×' close button closes F10 immediately.
    if l_click && close_btn[2] > close_btn[0] && hit_contains(close_btn, nx, ny) {
        menu::close(s);
        return true;
    }

    // 0b. Clicking or dragging the scrollbar track slides the entire viewport smoothly!
    if let Some((sb_rect, max_scroll)) = scrollbar_hit
        && max_scroll > 0.5
        && (dragging || (l_click && hit_contains(sb_rect, nx, ny)))
    {
        SCROLL_DRAGGING.store(true, std::sync::atomic::Ordering::Relaxed);
        let frac = ((ny - sb_rect[1]) / (sb_rect[3] - sb_rect[1]).max(0.001)).clamp(0.0, 1.0);
        let target_px = (frac * max_scroll).round() as i32;
        if VIEW_SCROLL_PX.swap(target_px, std::sync::atomic::Ordering::Relaxed) != target_px {
            return true;
        }
        return false;
    }
    if !l_click {
        return false;
    }

    // 1. Clicking a tab switches immediately.
    for (idx, r) in tabs_hit {
        if hit_contains(r, nx, ny) {
            let tabs_all = tabs(s);
            s.menu.look.row.resize(tabs_all.len(), 0);
            s.menu.look.tab = idx.min(tabs_all.len().saturating_sub(1));
            s.menu.look.choosing = None;
            s.menu.look.ask_reset = false;
            return true;
        }
    }

    // 2. Clicking a choice in the right-hand inspector applies it directly.
    for (choice_idx, r) in choices_hit {
        if hit_contains(r, nx, ny) {
            let tabs_all = tabs(s);
            let tab = s.menu.look.tab.min(tabs_all.len().saturating_sub(1));
            s.menu.look.row.resize(tabs_all.len(), 0);
            let list = rows(&tabs_all[tab]);
            let at = s.menu.look.row[tab].min(list.len().saturating_sub(1));
            if let Some(&item) = list.get(at) {
                s.menu.look.choosing = None;
                set_to(s, item, choice_idx);
                return true;
            }
        }
    }

    // 3. Clicking an option row selects it; clicking '<' or '>' changes its value in 1 click!
    for (row_idx, r, left_x, right_x) in rows_hit {
        if hit_contains(r, nx, ny) {
            let tabs_all = tabs(s);
            let tab = s.menu.look.tab.min(tabs_all.len().saturating_sub(1));
            s.menu.look.row.resize(tabs_all.len(), 0);
            let was_same = s.menu.look.row[tab] == row_idx;
            s.menu.look.row[tab] = row_idx;
            s.menu.look.choosing = None;
            if nx >= left_x && nx <= right_x {
                let mid = (left_x + right_x) * 0.5;
                act_on(s, if nx < mid { LEFT } else { RIGHT });
            } else if was_same {
                act_on(s, RIGHT);
            }
            return true;
        }
    }

    // 4. Clicking outside the floating modal closes F10 cleanly.
    if modal_rect[2] > modal_rect[0] && !hit_contains(modal_rect, nx, ny) {
        menu::close(s);
        return true;
    }

    false
}

struct PersistentCanvas {
    canvas: Canvas,
    w: u32,
    h: u32,
    chinese: bool,
    bg_see: u8,
    bg_pixels: Vec<u8>,
}

std::thread_local! {
    static CACHED_PAINT: std::cell::RefCell<Option<PersistentCanvas>> = const { std::cell::RefCell::new(None) };
}

/// The picture of `v` for an output `w` x `h`.
/// Paints ONLY the centered modal rectangle (up to 1536x864) using a persistent GDI
/// Canvas + cached static background frame (< 1.5 ms per repaint, zero GDI churn).
fn paint(v: &View, w: u32, h: u32) -> Option<(u32, u32, Vec<[u8; 4]>)> {
    if w < 64 || h < 36 {
        return None;
    }
    // Full 80% centered modal dimensions (up to 2048x1152 at 1440p — crisp and large!).
    let target_w = ((w as f32 * 0.80).round() as u32).clamp(640.min(w), 2048.min(w));
    let target_h = ((target_w as f32 * 9.0 / 16.0).round() as u32).min(h);
    let mw = ((target_h as f32 * 16.0 / 9.0).round() as u32).min(w).max(64);
    let mh = target_h.max(36);
    let screen_ox = (w.saturating_sub(mw) / 2) as f32;
    let screen_oy = (h.saturating_sub(mh) / 2) as f32;

    let k = (mw as f32 / 1920.0).min(mh as f32 / 1080.0);
    let geo = Geo {
        k,
        ox: (mw as f32 - 1920.0 * k) / 2.0,
        oy: (mh as f32 - 1080.0 * k) / 2.0,
        text: v.text,
    };
    let (fw, fh) = (w as f32, h as f32);
    // Normalize modal-local coords into full-window 0..1 coordinates for mouse hit-testing!
    let norm = |x0: f32, y0: f32, x1: f32, y1: f32| -> [f32; 4] {
        [
            (screen_ox + x0) / fw,
            (screen_oy + y0) / fh,
            (screen_ox + x1) / fw,
            (screen_oy + y1) / fh,
        ]
    };

    CACHED_PAINT.with(|cell| {
        let mut slot = cell.borrow_mut();
        let need_new = slot.as_ref().is_none_or(|p| p.w != mw || p.h != mh || p.chinese != v.chinese);
        if need_new {
            let canvas = Canvas::new(mw, mh, v.chinese)?;
            *slot = Some(PersistentCanvas {
                canvas,
                w: mw,
                h: mh,
                chinese: v.chinese,
                bg_see: u8::MAX,
                bg_pixels: Vec::new(),
            });
        }
        let pc = slot.as_mut()?;
        let c = &mut pc.canvas;

        let mut hit = HitLayout::default();
        hit.modal = norm(0.0, 0.0, mw as f32, mh as f32);

        // Rebuild static modal chrome ONLY when size or transparency changes; otherwise 0.15ms memcpy!
        if pc.bg_see != v.see || pc.bg_pixels.is_empty() {
            {
                let px = c.px();
                for chunk in px.chunks_exact_mut(4) {
                    chunk.copy_from_slice(&[0, 0, 0, 1]);
                }
            }
            let (fx0, fy0, fx1, fy1) = (geo.x(8.0), geo.y(6.0), geo.x(1912.0), geo.y(1074.0));
            let card_a = (1.0 - f32::from(v.see) / 160.0).clamp(0.88, 0.97);
            let rad = geo.s(20.0);
            // Main dark-carbon glass frame
            c.fill_rounded_fast(fx0, fy0, fx1, fy1, rad, PLUM_TL, card_a, true);
            // Top header band
            c.rect(fx0 + geo.s(2.0), fy0 + geo.s(4.0), fx1 - geo.s(2.0), geo.y(118.0), CARD_BG, 0.86, false);
            // Left category rail backdrop
            c.rect(fx0 + geo.s(2.0), geo.y(119.0), geo.x(350.0), geo.y(994.0), (0x0A, 0x0E, 0x19), 0.78, false);
            // Dividers: header bottom, rail right, footer top
            c.rect(fx0 + geo.s(2.0), geo.y(118.0), fx1 - geo.s(2.0), geo.y(119.5), BORDER_SUBTLE, 0.75, false);
            c.rect(geo.x(350.0), geo.y(119.0), geo.x(351.5), geo.y(994.0), BORDER_SUBTLE, 0.55, false);
            c.rect(fx0 + geo.s(2.0), geo.y(994.0), fx1 - geo.s(2.0), geo.y(995.5), BORDER_SUBTLE, 0.55, false);
            // Outer glass rim + top Teal -> Sunset Coral accent bar
            c.stroke_rounded_fast(fx0, fy0, fx1, fy1, rad, geo.s(1.6), BORDER_SUBTLE, 0.85);
            c.gradient(fx0 + rad, fy0, fx1 - rad, fy0 + geo.s(4.0), LILAC, PINK);

            // Bottom description card backdrop (full-width under options!)
            let (dx0, dy0, dx1, dy1) = (geo.x(382.0), geo.y(768.0), geo.x(1876.0), geo.y(970.0));
            c.fill_rounded_fast(dx0, dy0, dx1, dy1, geo.s(13.0), CARD_BG, 0.94, true);
            c.stroke_rounded_fast(dx0, dy0, dx1, dy1, geo.s(13.0), geo.s(1.2), BORDER_SUBTLE, 0.65);
            c.gradient(dx0 + geo.s(14.0), dy0, dx1 - geo.s(14.0), dy0 + geo.s(2.5), LILAC, PINK);

            // Top-Left Header: VICE CORE + BY HDPJIAX pill + subtitle
            c.text(geo.x(42.0), geo.y(46.0), "VICE CORE", (TITLE_FACE, geo.px(38.0), 700), LILAC);
            let bw = c.width("VICE CORE", (TITLE_FACE, geo.px(38.0), 700));
            {
                let auth = "BY HDPJIAX";
                let af = (TITLE_FACE, geo.px(19.0), 700);
                let aw = c.width(auth, af) + geo.s(22.0);
                let ax0 = geo.x(42.0) + bw + geo.s(16.0);
                let (ay0, ay1) = (geo.y(30.0), geo.y(62.0));
                c.fill_rounded_fast(ax0, ay0, ax0 + aw, ay1, geo.s(10.0), CARD_ROW, 0.94, true);
                c.stroke_rounded_fast(ax0, ay0, ax0 + aw, ay1, geo.s(10.0), geo.s(1.3), PINK, 0.90);
                c.text(ax0 + geo.s(11.0), (ay0 + ay1) * 0.5, auth, af, WHITE);
            }
            c.text(geo.x(42.0), geo.y(86.0), "Ajustes del motor  ·  VICE-CORE v3.0.0", (BODY_FACE, geo.px(18.0), 400), DIM);

            // Top-Right: Resolution pill + clickable '×' close button
            {
                let res_lbl = format!("{w}x{h}");
                let rf = (BODY_FACE, geo.px(18.0), 600);
                let rw = c.width(&res_lbl, rf) + geo.s(28.0);
                let (rx1, ry0, ry1) = (geo.x(1804.0), geo.y(38.0), geo.y(78.0));
                let rx0 = rx1 - rw;
                c.fill_rounded_fast(rx0, ry0, rx1, ry1, geo.s(18.0), CARD_ROW, 0.92, true);
                c.stroke_rounded_fast(rx0, ry0, rx1, ry1, geo.s(18.0), geo.s(1.2), GOLD, 0.78);
                c.text(rx0 + geo.s(14.0), (ry0 + ry1) * 0.5, &res_lbl, rf, GOLD);

                let (cx0, cy0, cx1, cy1) = (geo.x(1824.0), geo.y(38.0), geo.x(1874.0), geo.y(78.0));
                c.fill_rounded_fast(cx0, cy0, cx1, cy1, geo.s(10.0), CARD_ROW, 0.92, true);
                c.stroke_rounded_fast(cx0, cy0, cx1, cy1, geo.s(10.0), geo.s(1.2), BORDER_SUBTLE, 0.80);
                let xf = (BODY_FACE, geo.px(22.0), 600);
                let xw = c.width("X", xf);
                c.text((cx0 + cx1 - xw) * 0.5, (cy0 + cy1) * 0.5, "X", xf, IVORY);
            }

            c.flush_texts();
            pc.bg_pixels = c.px().to_vec();
            pc.bg_see = v.see;
        } else {
            c.px().copy_from_slice(&pc.bg_pixels);
        }
        hit.close_btn = norm(geo.x(1824.0), geo.y(38.0), geo.x(1874.0), geo.y(78.0));

    let tab_font = (BODY_FACE, geo.px(22.0), 600);
    let heading_font = (HEAD_FACE, geo.px(32.0), 700);
    let label_font = (BODY_FACE, geo.px(22.0), 600);
    let value_font = (BODY_FACE, geo.px(21.0), 400);
    let badge_font = (TITLE_FACE, geo.px(16.0), 700);
    let help_font = (BODY_FACE, geo.px(20.0), 400);

    // 1. Left Category Rail (clean vertical list — all tabs fit comfortably!)
    let mut rail_y = 138.0f32;
    let rail_h = 48.0f32;
    let rail_gap = 6.0f32;
    for (i, name) in v.tabs.iter().enumerate() {
        let active = i == v.tab;
        let (tx0, ty0, tx1, ty1) = (geo.x(22.0), geo.y(rail_y), geo.x(330.0), geo.y(rail_y + rail_h));
        hit.tabs.push((i, norm(tx0, ty0, tx1, ty1)));
        if active {
            c.fill_rounded_fast(tx0, ty0, tx1, ty1, geo.s(10.0), CARD_SEL, 0.96, true);
            c.stroke_rounded_fast(tx0, ty0, tx1, ty1, geo.s(10.0), geo.s(1.2), LILAC, 0.65);
            c.rect(tx0 + geo.s(2.0), ty0 + geo.s(10.0), tx0 + geo.s(6.5), ty1 - geo.s(10.0), LILAC, 1.0, true);
        }
        let fitted_tab = c.fitted(name, tab_font, geo.s(268.0));
        c.text(geo.x(42.0), (ty0 + ty1) * 0.5, &fitted_tab, tab_font, if active { WHITE } else { DIM });
        rail_y += rail_h + rail_gap;
    }

    // 2. Right Workspace: Category Title + Counter
    let active_tab_name = v.tabs.get(v.tab).map(String::as_str).unwrap_or("AJUSTES");
    c.text(geo.x(384.0), geo.y(160.0), &active_tab_name.to_uppercase(), heading_font, WHITE);

    // 3. Full-Width Rounded Option Rows with '< Value >' + Status Pill Badges
    let (top, bottom): (f32, f32) = (202.0, 744.0);
    let mut ys: Vec<(f32, f32)> = Vec::with_capacity(v.lines.len());
    let mut y = top;
    for (i, l) in v.lines.iter().enumerate() {
        if matches!(l, Line::Heading(_)) {
            if i > 0 {
                y += 14.0;
            }
            ys.push((y, y + 40.0));
            y += 40.0;
        } else {
            ys.push((y, y + 64.0));
            y += 64.0;
        }
    }
    let content_end = y;
    let max_scroll = (content_end - bottom).max(0.0);
    // Sync viewport scroll: reset on tab switch, auto-follow keyboard Up/Down,
    // and let mouse wheel / scrollbar slide freely!
    let nav_key = ((v.tab as u64) << 32) | (v.picked as u64);
    let prev_nav = LAST_NAV_STATE.swap(nav_key, std::sync::atomic::Ordering::Relaxed);
    let prev_tab = (prev_nav >> 32) as usize;
    let mut scroll: f32 = if prev_nav == u64::MAX || prev_tab != v.tab {
        VIEW_SCROLL_PX.store(0, std::sync::atomic::Ordering::Relaxed);
        0.0
    } else {
        VIEW_SCROLL_PX.load(std::sync::atomic::Ordering::Relaxed) as f32
    };
    if prev_nav != nav_key && let Some(&(_, end)) = ys.get(v.picked) {
        let at = v.picked;
        let first = if at > 0 && matches!(v.lines[at - 1], Line::Heading(_)) {
            at - 1
        } else {
            at
        };
        if end - scroll > bottom {
            scroll = end - bottom;
        }
        if ys[first].0 - scroll < top {
            scroll = ys[first].0 - top;
        }
    }
    scroll = scroll.clamp(0.0, max_scroll);
    VIEW_SCROLL_PX.store(scroll.round() as i32, std::sync::atomic::Ordering::Relaxed);

    let (lx0, lx1): (f32, f32) = (382.0, 1844.0);
    let mut counter = (0usize, 0usize);
    for (i, (l, &(y0, y1))) in v.lines.iter().zip(&ys).enumerate() {
        if matches!(l, Line::Row { .. }) {
            counter.1 += 1;
            if i == v.picked {
                counter.0 = counter.1;
            }
        }
        let (y0, y1) = (y0 - scroll, y1 - scroll);
        if y0 < top - 0.5 || y1 > bottom + 0.5 {
            continue;
        }
        if matches!(l, Line::Heading(_))
            && ys.get(i + 1).is_some_and(|&(_, next)| next - scroll > bottom + 0.5)
        {
            continue;
        }
        let mid = geo.y((y0 + y1) * 0.5);
        match l {
            Line::Heading(title) => {
                c.text(geo.x(lx0 + 6.0), mid, title, (TITLE_FACE, geo.px(21.0), 700), LILAC);
            }
            Line::Row { label, value, dim, pending, .. } => {
                let picked = i == v.picked;
                let (rx0, ry0, rx1, ry1) = (geo.x(lx0), geo.y(y0 + 3.0), geo.x(lx1), geo.y(y1 - 3.0));
                hit.rows.push((
                    counter.1.saturating_sub(1),
                    norm(rx0, ry0, rx1, ry1),
                    (screen_ox + geo.x(980.0)) / fw,
                    (screen_ox + geo.x(1640.0)) / fw,
                ));
                let row_r = geo.s(10.0);
                c.fill_rounded_fast(rx0, ry0, rx1, ry1, row_r, if picked { CARD_SEL } else { CARD_ROW }, if picked { 0.96 } else { 0.72 }, true);
                if picked {
                    c.rect(rx0 + geo.s(2.0), ry0 + geo.s(8.0), rx0 + geo.s(6.5), ry1 - geo.s(8.0), LILAC, 1.0, true);
                    c.stroke_rounded_fast(rx0, ry0, rx1, ry1, row_r, geo.s(1.4), LILAC, 0.80);
                } else {
                    c.stroke_rounded_fast(rx0, ry0, rx1, ry1, row_r, geo.s(0.9), BORDER_SUBTLE, 0.32);
                }
                // Left: Option Label
                let lbl_col = if picked { WHITE } else if *dim { DIM } else { IVORY };
                let fitted_lbl = c.fitted(label, label_font, geo.s(540.0));
                c.text(geo.x(lx0 + 24.0), mid, &fitted_lbl, label_font, lbl_col);

                // Center: '<   Value   >' selector
                let chev_col = if picked { LILAC } else if *dim { BORDER_SUBTLE } else { DIM };
                c.text(geo.x(996.0), mid, "<", label_font, chev_col);
                let fitted_val = c.fitted(value, value_font, geo.s(540.0));
                let vw = c.width(&fitted_val, value_font);
                c.text(geo.x(1312.0) - vw * 0.5, mid, &fitted_val, value_font, if picked { WHITE } else if *dim { DIM } else { IVORY });
                c.text(geo.x(1612.0), mid, ">", label_font, chev_col);

                // Right: Colored Status Pill Badge ('AL INSTANTE' / 'REINICIO' / 'ENTORNO')
                let (b_txt, b_col) = if *dim {
                    ("ENTORNO", PINK)
                } else if *pending {
                    ("REINICIO", GOLD)
                } else {
                    ("AL INSTANTE", MINT)
                };
                let (bx0, by0, bx1, by1) = (geo.x(1660.0), geo.y(y0 + 14.0), geo.x(1826.0), geo.y(y1 - 14.0));
                c.fill_rounded_fast(bx0, by0, bx1, by1, geo.s(14.0), b_col, 0.14, true);
                c.stroke_rounded_fast(bx0, by0, bx1, by1, geo.s(14.0), geo.s(1.1), b_col, 0.72);
                let btw = c.width(b_txt, badge_font);
                c.text((bx0 + bx1 - btw) * 0.5, mid, b_txt, badge_font, b_col);
            }
        }
    }

    // Counter at top right of workspace: "1 / 21"
    if counter.0 > 0 {
        let cnt = format!("{} / {}", counter.0, counter.1);
        let cf = (BODY_FACE, geo.px(20.0), 600);
        c.text_right(geo.x(1874.0), geo.y(160.0), &cnt, cf, DIM);
    }

    // Clickable & Draggable Scrollbar (right edge of list)
    let total = content_end - top;
    if max_scroll > 0.5 {
        let (bx0, bx1) = (geo.x(1860.0), geo.x(1874.0));
        let (sy0, sy1) = (geo.y(top + 4.0), geo.y(bottom - 4.0));
        hit.scrollbar = Some((norm(bx0 - geo.s(12.0), sy0, bx1 + geo.s(12.0), sy1), max_scroll));
        c.fill_rounded_fast(bx0, sy0, bx1, sy1, geo.s(7.0), CARD_ROW, 0.85, true);
        c.stroke_rounded_fast(bx0, sy0, bx1, sy1, geo.s(7.0), geo.s(1.0), BORDER_SUBTLE, 0.55);
        let shown = ((bottom - top) / total).clamp(0.10, 1.0);
        let thumb_h = ((bottom - top - 8.0) * shown).max(48.0);
        let travel = (bottom - top - 8.0 - thumb_h).max(0.0);
        let t0 = top + 4.0 + travel * (scroll / max_scroll).clamp(0.0, 1.0);
        let t1 = t0 + thumb_h;
        c.fill_rounded_fast(bx0 + geo.s(1.5), geo.y(t0), bx1 - geo.s(1.5), geo.y(t1), geo.s(5.5), LILAC, 0.94, true);
    }

    // 4. Bottom Description Card (option title + wrapped description + status note)
    let (hx0, hx1): (f32, f32) = (408.0, 1848.0);
    c.text(geo.x(hx0), geo.y(804.0), &v.help_title, (HEAD_FACE, geo.px(25.0), 700), LILAC);
    let mut hy = 842.0f32;
    for l in c.wrap(&v.help_text, help_font, geo.s(hx1 - hx0)).into_iter().take(2) {
        c.text(geo.x(hx0), geo.y(hy), &l, help_font, IVORY);
        hy += 32.0;
    }
    if let Some(note) = v.notes.first() {
        let clean = note.replace('\t', "  ·  ");
        let fitted_note = c.fitted(&clean, (BODY_FACE, geo.px(19.0), 600), geo.s(hx1 - hx0));
        c.text(geo.x(hx0), geo.y(938.0), &fitted_note, (BODY_FACE, geo.px(19.0), 600), GOLD);
    }

    // 5. Bottom Footer Controls Legend
    let foot_mid = geo.y(1036.0);
    let foot_px = geo.px(26.0);
    let mut right = geo.x(1876.0);
    for (word, key) in v.words.buttons.iter().rev() {
        right = foot_button(c, geo, right, foot_mid, word, *key, v.pad, foot_px);
        right -= geo.s(36.0);
    }
    if let Some(note) = &v.foot_note {
        let f = (BODY_FACE, geo.px(24.0), 400);
        let beside = right - geo.x(33.0);
        let (mid, room) = if c.width(note, f) <= beside {
            (foot_mid, beside)
        } else {
            (geo.y(990.0), geo.s(1851.0))
        };
        let note = c.fitted(note, f, room);
        c.text(geo.x(33.0), mid, &note, f, PINK);
    }

    // Reset the tab? Over all of it.
    if v.ask_reset {
        c.rect(0.0, 0.0, w as f32, h as f32, (0x72, 0x3A, 0x60), 1.0, true);
        let big = (HEAD_FACE, geo.px(80.0), 400);
        let mut yy = 448.0;
        for l in c.wrap(&v.words.reset_title, big, geo.s(900.0)) {
            c.text(geo.x(480.0), geo.y(yy), &l, big, WHITE);
            yy += 86.0;
        }
        let ly = yy - 86.0 + 53.0;
        c.gradient(
            geo.x(480.0),
            geo.y(ly),
            geo.x(1130.0),
            geo.y(ly) + geo.s(2.0).max(1.0),
            PINK,
            mix_rgb(PINK, (0x72, 0x3A, 0x60), 0.8),
        );
        let mut ty = ly + 45.0;
        for l in c.wrap(&v.words.reset_text, help_font, geo.s(620.0)) {
            c.text(geo.x(480.0), geo.y(ty), &l, help_font, WHITE);
            ty += 39.0;
        }
        let mut right = geo.x(1884.0);
        right = foot_button(
            c,
            geo,
            right,
            foot_mid,
            &v.words.no,
            'B',
            v.pad,
            foot_px,
        );
        right -= geo.s(36.0);
        foot_button(
            c,
            geo,
            right,
            foot_mid,
            &v.words.yes,
            'A',
            v.pad,
            foot_px,
        );
    }
    *HIT_LAYOUT.lock().unwrap_or_else(|e| e.into_inner()) = hit;
    Some((mw, mh, c.snapshot_rgba()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn untested_tabs() {
        assert_eq!(untested_tab("shadow_soft_shadows"), 1);
        assert_eq!(untested_tab("rt_local_shadows"), 1);
        assert_eq!(untested_tab("water_quality"), 3);
        assert_eq!(untested_tab("texture_distance_hd_models"), 2);
        assert_eq!(untested_tab("object_detail_distance"), 2);
        assert_eq!(untested_tab("lighting_quality"), 0);
    }

    #[test]
    fn controls_tab_includes_keyboard_driving_toggle() {
        let controls = LAYOUT
            .iter()
            .find(|(tab, _)| *tab == "look.tab.controls")
            .expect("controls tab");
        assert!(
            controls
                .1
                .iter()
                .any(|(_, items)| items.contains(&"*keyboard_driving"))
        );
    }

    fn sample(ask_reset: bool) -> View {
        let row = |label: &str, control| Line::Row {
            label: label.into(),
            value: "b".into(),
            values: vec!["a".into(), "b".into()],
            control,
            dim: false,
            pending: true,
        };
        View {
            chinese: false,
            title: "LARP SETTINGS".into(),
            tabs: (0..7).map(|i| format!("TAB NUMBER {i}")).collect(),
            tab: 5,
            lines: vec![
                Line::Heading("H".into()),
                row("one", Control::Choice),
                row("two", Control::Switch(true)),
            ],
            picked: 1,
            help_title: "T".into(),
            help_text: "some help text that wraps".into(),
            options: vec![("a".into(), true), ("b".into(), false)],
            choosing: None,
            notes: vec!["note\tplain".into()],
            foot_note: Some("pending".into()),
            pad: false,
            ask_reset,
            see: 20,
            text: 1.0,
            words: Words {
                options: "Options".into(),
                buttons: [
                    ('Y', "RESET ALL"),
                    ('X', "RESET"),
                    ('T', "TAB"),
                    ('A', "SELECT"),
                    ('B', "BACK"),
                ]
                .map(|(k, w)| (w.to_owned(), k)),
                reset_title: "RESET?".into(),
                reset_text: "text".into(),
                yes: "YES".into(),
                no: "NO".into(),
            },
        }
    }

    #[test]
    fn paints() {
        for ask in [false, true] {
            let (w, h, px) = paint(&sample(ask), 1280, 720).expect("painted");
            assert_eq!(px.len(), (w * h) as usize);
            assert!(px.iter().any(|p| p[3] == 255));
        }
        // The background is see-through.
        let (_, _, px) = paint(&sample(false), 1280, 720).unwrap();
        assert!(px.iter().any(|p| p[3] > 0 && p[3] < 255));
    }

    /// A picture of the look in `LARP_MENU_SHOT` (a .ppm file), to compare with Darner's.
    #[test]
    #[ignore = "writes a picture; run with LARP_MENU_SHOT"]
    fn look_picture() {
        let Some(path) = std::env::var_os("LARP_MENU_SHOT") else {
            return;
        };
        let (w, h, px) = paint(&sample(false), 1920, 1080).unwrap();
        let mut ppm = format!("P6\n{w} {h}\n255\n").into_bytes();
        for p in px {
            ppm.extend_from_slice(&p[..3]);
        }
        std::fs::write(path, ppm).unwrap();
    }
}
