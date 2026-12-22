// SPDX-License-Identifier: MIT

//! Mesmer Glass: a COSMIC panel applet. The panel button opens a popup with a live liquidGL lens preview and the
//! lens controls (refraction, frost, magnify, tilt, reveal, shadow). One lens layer.

use crate::glass::{self, GlassProgram, Settings};
use cosmic::app::{Core, Task};
use cosmic::iced::core::window;
use cosmic::iced::window::Id;
use cosmic::iced::{Length, Rectangle, Subscription};
use cosmic::surface::action::{app_popup, destroy_popup};
use cosmic::widget::{self, slider};
use cosmic::{Element, theme};
use std::time::Instant;

const ICON: &[u8] = include_bytes!("../data/icons/mesmer-glass-symbolic.svg");

/// Default refraction: double the first value tried (0.06), as in the iced tester.
const DEFAULT_REFRACTION: f32 = 0.12;
/// Size of the live preview in the popup, in logical pixels.
const PREVIEW_W: f32 = 320.0;
const PREVIEW_H: f32 = 200.0;

pub const APP_ID: &str = "mesmer-glass-applet";
const TOOLTIP: &str = "Mesmer Glass";

pub struct App {
    core: Core,
    popup: Option<Id>,
    start: Instant,
    settings: Settings,
}

#[derive(Clone, Debug)]
pub enum Message {
    Frame(Instant),
    Refraction(f32),
    Frost(f32),
    Magnify(f32),
    TiltX(f32),
    TiltY(f32),
    Reveal(f32),
    Shadow(f32),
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
        let preview = cosmic::iced::widget::shader(GlassProgram { settings: s })
            .width(Length::Fixed(PREVIEW_W))
            .height(Length::Fixed(PREVIEW_H));


        let list = widget::Column::new()
            .spacing(space.space_xs)
            .push(preview)
            .push(labelled(
                format!("Refraction {:.3}", s.refraction),
                tuned(0.0..=0.3, s.refraction, Message::Refraction),
            ))
            .push(labelled(
                format!("Frost {:.2}", s.frost),
                tuned(0.0..=1.0, s.frost, Message::Frost),
            ))
            .push(labelled(
                format!("Magnify {:.2}", s.magnify),
                tuned(0.5..=2.0, s.magnify, Message::Magnify),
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
        let framed = widget::container(self.core.applet.popup_container(list))
            .padding([DRAG_MARGIN_V, DRAG_MARGIN_H]);
        Element::from(framed)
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
        let app = App {
            core,
            popup: None,
            start: Instant::now(),
            settings: Settings {
                time: 0.0,
                refraction: DEFAULT_REFRACTION,
                frost: 0.0,
                magnify: 1.0,
                tilt_x: 0.0,
                tilt_y: 0.0,
                reveal: 1.0,
                shadow: 0.0,
                drift: false,
            },
        };
        (app, Task::none())
    }

    fn on_close_requested(&self, id: window::Id) -> Option<Message> {
        Some(Message::PopupClosed(id))
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        trace_slider(&message, self.start);
        let s = &mut self.settings;
        match message {
            Message::Frame(now) => s.time = glass::elapsed(self.start, now),
            Message::Refraction(v) => s.refraction = v,
            Message::Frost(v) => s.frost = v,
            Message::Magnify(v) => s.magnify = v,
            Message::TiltX(v) => s.tilt_x = v,
            Message::TiltY(v) => s.tilt_y = v,
            Message::Reveal(v) => s.reveal = v,
            Message::Shadow(v) => s.shadow = v,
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

    fn subscription(&self) -> Subscription<Message> {
        // Animate only while the popup is open; the panel button needs no frames.
        if self.popup.is_some() && self.settings.drift {
            cosmic::iced::window::frames().map(|(_, now)| Message::Frame(now))
        } else {
            Subscription::none()
        }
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
    let step = (hi - lo) / 400.0;
    let per_notch = (hi - lo) / WHEEL_NOTCHES_PER_RANGE;
    let value = value.clamp(lo, hi);
    let bar = slider(range, value, on_change).step(step);
    cosmic::iced::widget::mouse_area(bar)
        .on_scroll(move |delta: cosmic::iced::mouse::ScrollDelta| {
            // Wheel up lowers the value (owner's choice: the direction was backwards); trackpad pixels count as notches.
            let notches = match delta {
                cosmic::iced::mouse::ScrollDelta::Lines { y, .. } => y,
                cosmic::iced::mouse::ScrollDelta::Pixels { y, .. } => y / PIXELS_PER_NOTCH,
            };
            let next = (value - notches * per_notch).clamp(lo, hi);
            on_change(next)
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
