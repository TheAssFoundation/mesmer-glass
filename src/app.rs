// SPDX-License-Identifier: MIT

//! Mesmer Glass: a COSMIC panel applet. The panel button opens a popup with the material chooser and the
//! lens controls (refraction, magnify, frost, tilt, reveal, shadow). The compositor draws the glass.

use crate::materials::{self, CATEGORIES, MAX_REFRACTION, Settings, Store};
use crate::system;
use cosmic::app::{Core, Task};
use cosmic::iced::core::window;
use cosmic::iced::window::Id;
use cosmic::iced::{Length, Rectangle};
use cosmic::surface::action::{app_popup, destroy_popup};
use cosmic::widget::{self, slider};
use cosmic::{Element, theme};
use std::time::Instant;

const ICON: &[u8] = include_bytes!("../data/icons/mesmer-glass-symbolic.svg");

/// Width of the popup's content, in logical pixels.
const CONTENT_W: f32 = 376.0;

/// COSMIC's applet popups are 360 px wide, too narrow for two columns of names.
fn popup_limits() -> cosmic::iced::Limits {
    let width = CONTENT_W + 32.0;
    cosmic::iced::Limits::NONE.min_height(1.0).min_width(width).max_width(width).max_height(1000.0)
}

pub const APP_ID: &str = "mesmer-glass-applet";
const TOOLTIP: &str = "Mesmer Glass";

pub struct App {
    core: Core,
    popup: Option<Id>,
    start: Instant,
    settings: Settings,
    /// The shared settings (material and lens values) that the glass surfaces of the desktop read.
    store: Store,
    material: &'static str,
    /// Labradorite's flash travels by itself.
    sweep: bool,
    /// What the popup shows.
    tab: Tab,
    /// The category open in the material chooser.
    category: usize,
    /// COSMIC's own frost thickness and glass opacity (the same values as in Settings > Appearance).
    system: system::Glass,
    /// When the applet last wrote them: older echoes from the theme are ignored while a slider moves.
    system_written: Option<Instant>,
    /// What is left of a wheel notch over the Frost slider.
    frost_wheel: f32,
    /// The last wheel event there, until its twin has come.
    frost_wheel_twin: Option<(f32, Instant)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Material,
    Lens,
}

#[derive(Clone, Debug)]
pub enum Message {
    Refraction(f32),
    Frost(f32),
    /// Wheel notches over the Frost slider.
    FrostWheel(f32),
    Opacity(f32),
    Fringe(f32),
    Magnify(f32),
    TiltX(f32),
    TiltY(f32),
    Reveal(f32),
    Shadow(f32),
    Tab(Tab),
    Category(usize),
    Material(&'static str),
    Sweep(bool),
    PopupClosed(Id),
    Surface(cosmic::surface::Action<Message>),
}

/// One row of the popup: a label on the left, the control on the right.
fn labelled<'a>(label: String, control: Element<'a, Message>) -> Element<'a, Message> {
    let space = theme::spacing();
    widget::Row::new()
        .align_y(cosmic::iced::Alignment::Center)
        .spacing(space.space_s)
        .push(widget::text::body(label).width(Length::Fixed(120.0)))
        .push(control)
        .into()
}

impl App {
    fn icon(&self) -> widget::icon::Handle {
        let mut handle = widget::icon::from_svg_bytes(ICON);
        handle.symbolic = true;
        handle
    }

    fn popup_content(&self) -> Element<'_, Message> {
        let space = theme::spacing();
        let s = self.settings;
        let tab = |label: &'static str, tab: Tab| {
            widget::button::text(label)
                .class(if self.tab == tab { theme::Button::Suggested } else { theme::Button::Standard })
                .on_press(Message::Tab(tab))
        };
        let name = materials::find(self.material).map_or("", |(_, m)| m.name);
        let head = widget::Row::new()
            .align_y(cosmic::iced::Alignment::Center)
            .spacing(space.space_xs)
            .push(tab("Material", Tab::Material))
            .push(tab("Lens", Tab::Lens))
            .push(widget::Space::new().width(Length::Fill))
            .push(widget::text::body(name));
        let list = widget::Column::new()
            .spacing(space.space_xs)
            .padding(space.space_s)
            .width(Length::Fixed(CONTENT_W + 2.0 * f32::from(space.space_s)))
            .push(head);
        if self.tab == Tab::Material {
            let framed = widget::container(self.core.applet.popup_container(list.push(self.chooser())).limits(popup_limits()))
                .padding([DRAG_MARGIN_V, DRAG_MARGIN_H]);
            return Element::from(framed);
        }
        let list = list
            .push(labelled(
                format!("Refraction {:.3}", s.refraction),
                tuned(0.0..=MAX_REFRACTION, s.refraction, Message::Refraction),
            ))
            .push(labelled(
                format!("Magnify {:.2}", s.magnify),
                tuned(0.5..=2.0, s.magnify, Message::Magnify),
            ))
            .push(labelled(
                format!("Frost {}", self.system.frost + 1),
                wheeled(0.0..=1.0, self.system.frost_unit(), Message::Frost, Message::FrostWheel),
            ))
            .push(labelled(
                format!("Glass opacity {:.0}%", self.system.opacity * 100.0),
                tuned(0.0..=1.0, self.system.opacity, Message::Opacity),
            ))
            .push(labelled(
                format!("Colour fringe {:.2}", s.aberration),
                tuned(0.0..=1.0, s.aberration, Message::Fringe),
            ))
            .push(labelled(
                format!("Tilt X {:.0}", s.tilt_x),
                tuned(-45.0..=45.0, s.tilt_x, Message::TiltX),
            ))
            .push(labelled(
                format!("Tilt Y {:.0}", s.tilt_y),
                tuned(-45.0..=45.0, s.tilt_y, Message::TiltY),
            ))
            .push(labelled(
                format!("Reveal {:.2}", s.reveal),
                tuned(0.0..=1.0, s.reveal, Message::Reveal),
            ))
            .push(labelled(
                format!("Shadow {:.2}", s.shadow),
                tuned(0.0..=1.0, s.shadow, Message::Shadow),
            ));

        // Transparent margin: the drag stays inside the popup's surface when the pointer leaves the visible panel.
        let framed = widget::container(self.core.applet.popup_container(list).limits(popup_limits()))
            .padding([DRAG_MARGIN_V, DRAG_MARGIN_H]);
        Element::from(framed)
    }
}

impl App {
    /// Categories on the left, the materials of the open category on the right. A material whose shader
    /// is not ported yet is listed but cannot be chosen.
    fn chooser(&self) -> Element<'_, Message> {
        let space = theme::spacing();
        let mut categories = widget::Column::new().spacing(space.space_xxxs).width(Length::Fixed(176.0));
        for (index, category) in CATEGORIES.iter().enumerate() {
            categories = categories.push(
                widget::button::text(category.name)
                    .class(if index == self.category { theme::Button::Suggested } else { theme::Button::MenuItem })
                    .width(Length::Fill)
                    .on_press(Message::Category(index)),
            );
        }
        let mut list = widget::Column::new().spacing(space.space_xxxs).width(Length::Fill);
        for material in CATEGORIES[self.category].materials {
            let button = widget::button::text(material.name)
                .class(if material.key == self.material {
                    theme::Button::Suggested
                } else {
                    theme::Button::MenuItem
                })
                .width(Length::Fill);
            list = list.push(if material.ported { button.on_press(Message::Material(material.key)) } else { button });
        }
        let note = widget::text::caption("The animated materials are not ported yet.");
        widget::Column::new()
            .spacing(space.space_xs)
            .width(Length::Fixed(CONTENT_W))
            .push(widget::Row::new().spacing(space.space_xs).push(categories).push(list))
            .push_maybe(materials::has_sweep(self.material).then(|| {
                widget::settings::item("Play sweep", widget::toggler(self.sweep).on_toggle(Message::Sweep))
            }))
            .push(note)
            .into()
    }
}

impl cosmic::Application for App {
    type Executor = cosmic::SingleThreadExecutor;
    type Flags = ();
    type Message = Message;
    const APP_ID: &'static str = APP_ID;

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(core: Core, _flags: Self::Flags) -> (Self, Task<Message>) {
        let store = Store::open();
        system::drop_private_frost();
        let system = system::Glass::read();
        let material = store.material();
        let app = App {
            core,
            popup: None,
            start: Instant::now(),
            settings: Settings { frost: system.frost_unit(), ..store.settings() },
            system,
            system_written: None,
            frost_wheel: 0.0,
            frost_wheel_twin: None,
            category: materials::find(material).map_or(0, |(index, _)| index),
            material,
            sweep: store.sweep(),
            store,
            tab: Tab::Material,
        };
        (app, Task::none())
    }

    fn on_close_requested(&self, id: window::Id) -> Option<Message> {
        Some(Message::PopupClosed(id))
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        trace_slider(&message, self.start);
        let s = &mut self.settings;
        let keep = |key: &str, value: f32| self.store.set_number(key, value);
        match &message {
            Message::Refraction(v) => keep("refraction", *v),
            Message::Fringe(v) => keep("aberration", *v),
            Message::Magnify(v) => keep("magnify", *v),
            Message::TiltX(v) => keep("tilt_x", *v),
            Message::TiltY(v) => keep("tilt_y", *v),
            Message::Reveal(v) => keep("reveal", *v),
            Message::Shadow(v) => keep("shadow", *v),
            _ => {}
        }
        match message {
            Message::Refraction(v) => s.refraction = v,
            Message::FrostWheel(notches) if system::is_twin(notches, Instant::now(), &mut self.frost_wheel_twin) => {}
            Message::Frost(_) | Message::FrostWheel(_) => {
                let to = match message {
                    // wheel up lowers the value here too
                    Message::FrostWheel(notches) => self.system.frost_after(-notches, &mut self.frost_wheel),
                    Message::Frost(to) => to,
                    _ => return Task::none(),
                };
                let level = system::frost_level(to);
                if level != self.system.frost {
                    self.system.frost = level;
                    s.frost = self.system.frost_unit();
                    self.system_written = Some(Instant::now());
                    system::set_frost(level);
                }
            }
            Message::Opacity(v) => {
                self.system.opacity = v.clamp(0.0, 1.0);
                self.system_written = Some(Instant::now());
                system::set_opacity(self.system.opacity);
            }
            Message::Fringe(v) => s.aberration = v,
            Message::Magnify(v) => s.magnify = v,
            Message::TiltX(v) => s.tilt_x = v,
            Message::TiltY(v) => s.tilt_y = v,
            Message::Reveal(v) => s.reveal = v,
            Message::Shadow(v) => s.shadow = v,
            Message::Tab(tab) => self.tab = tab,
            Message::Category(index) => self.category = index.min(CATEGORIES.len() - 1),
            Message::Material(key) => {
                self.material = materials::usable(key);
                self.store.set_material(self.material);
            }
            Message::Sweep(on) => {
                self.sweep = on;
                self.store.set_sweep(on);
            }
            Message::PopupClosed(id) => {
                if self.popup == Some(id) {
                    self.popup = None;
                }
            }
            Message::Surface(action) => {
                return cosmic::task::message(cosmic::Action::Surface(action));
            }
        }
        Task::none()
    }

    /// Settings (or anything else) changed the system theme: follow it, so both sets of sliders agree.
    fn system_theme_update(
        &mut self,
        _keys: &[&'static str],
        new_theme: &cosmic::cosmic_theme::Theme,
    ) -> Task<Message> {
        let own_echo = self.system_written.is_some_and(|at| at.elapsed() < std::time::Duration::from_millis(700));
        if !own_echo {
            self.system = system::Glass::of(new_theme);
            self.settings.frost = self.system.frost_unit();
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let have_popup = self.popup;
        let btn = self
            .core
            .applet
            .icon_button_from_handle(self.icon())
            .on_press_with_rectangle(move |offset, bounds| {
                if let Some(id) = have_popup {
                    Message::Surface(destroy_popup(id))
                } else {
                    Message::Surface(app_popup::<App>(
                        |_| Default::default(),
                        move |state: &mut App| {
                            let new_id = Id::unique();
                            state.popup = Some(new_id);
                            let mut popup_settings = state.core.applet.get_popup_settings(
                                state.core.main_window_id().unwrap(),
                                new_id,
                                None,
                                None,
                                None,
                            );
                            popup_settings.positioner.anchor_rect = Rectangle {
                                x: (bounds.x - offset.x) as i32,
                                y: (bounds.y - offset.y) as i32,
                                width: bounds.width as i32,
                                height: bounds.height as i32,
                            };
                            popup_settings
                        },
                        Some(Box::new(move |state: &App| {
                            state.popup_content().map(cosmic::Action::App)
                        })),
                    ))
                }
            });

        Element::from(self.core.applet.applet_tooltip::<Message>(
            btn,
            TOOLTIP,
            self.popup.is_some(),
            Message::Surface,
            None,
        ))
    }

    fn style(&self) -> Option<cosmic::iced::theme::Style> {
        Some(cosmic::applet::style())
    }
}

/// A full slider sweep is this many wheel notches (100 notches: 1% per notch).
const WHEEL_NOTCHES_PER_RANGE: f32 = 100.0;
/// Trackpad pixels per wheel notch.
const PIXELS_PER_NOTCH: f32 = 40.0;
/// Transparent margin around the popup, so a drag that leaves the visible popup stays inside the surface.
const DRAG_MARGIN_H: f32 = 210.0;
const DRAG_MARGIN_V: f32 = 160.0;

/// A slider with fine steps (1/400 of its range, instead of the iced default of 1) and plain mouse wheel
/// support: each wheel notch moves one step. Ctrl+wheel is the only wheel behaviour in the stock slider.
fn tuned<'a>(
    range: std::ops::RangeInclusive<f32>,
    value: f32,
    on_change: fn(f32) -> Message,
) -> Element<'a, Message> {
    let (lo, hi) = (*range.start(), *range.end());
    let per_notch = (hi - lo) / WHEEL_NOTCHES_PER_RANGE;
    let value = value.clamp(lo, hi);
    // Wheel up lowers the value (owner's choice: the direction was backwards).
    wheeled(range, value, on_change, move |notches| on_change((value - notches * per_notch).clamp(lo, hi)))
}

/// A slider whose wheel does what `on_wheel` makes of the notches; trackpad pixels count as parts of one.
fn wheeled<'a>(
    range: std::ops::RangeInclusive<f32>,
    value: f32,
    on_change: fn(f32) -> Message,
    on_wheel: impl Fn(f32) -> Message + 'a,
) -> Element<'a, Message> {
    let (lo, hi) = (*range.start(), *range.end());
    let bar = slider(range, value.clamp(lo, hi), on_change).step((hi - lo) / 400.0);
    cosmic::iced::widget::mouse_area(bar)
        .on_scroll(move |delta: cosmic::iced::mouse::ScrollDelta| {
            on_wheel(match delta {
                cosmic::iced::mouse::ScrollDelta::Lines { y, .. } => y,
                cosmic::iced::mouse::ScrollDelta::Pixels { y, .. } => y / PIXELS_PER_NOTCH,
            })
        })
        .into()
}

/// Off by default. Create ~/.local/state/mesmer-glass/slider-trace to log every slider value the applet
/// receives (time since start, control, value) to ~/.local/state/mesmer-glass/slider-trace.log.
fn trace_slider(message: &Message, start: Instant) {
    let Some(home) = std::env::var_os("HOME") else { return };
    let dir = std::path::PathBuf::from(home).join(".local/state/mesmer-glass");
    if !dir.join("slider-trace").exists() {
        return;
    }
    // popup lifecycle lines (no value): close callbacks and surface actions, with the same clock
    let text = match message {
        Message::PopupClosed(id) => Some(format!("popup-closed {id:?}")),
        Message::Surface(_) => Some("surface-action".to_string()),
        _ => None,
    };
    if let Some(text) = text {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join("slider-trace.log"))
        {
            let _ = writeln!(f, "{:10.3} {text}", start.elapsed().as_secs_f32());
        }
        return;
    }
    let (name, value) = match message {
        Message::Refraction(v) => ("refraction", *v),
        Message::Frost(v) => ("frost", *v),
        Message::Opacity(v) => ("opacity", *v),
        Message::Fringe(v) => ("aberration", *v),
        Message::Magnify(v) => ("magnify", *v),
        Message::TiltX(v) => ("tilt_x", *v),
        Message::TiltY(v) => ("tilt_y", *v),
        Message::Reveal(v) => ("reveal", *v),
        Message::Shadow(v) => ("shadow", *v),
        _ => return,
    };
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("slider-trace.log"))
    {
        let t = start.elapsed().as_secs_f32();
        let _ = writeln!(f, "{t:10.3} {name} {value:.4}");
    }
}
