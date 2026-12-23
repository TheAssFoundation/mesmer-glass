// SPDX-License-Identifier: MIT

//! Mesmer Glass, a COSMIC panel applet: a liquidGL-style glass lens (naughtyduk/liquidGL 88f681a, MIT).

mod app;
mod glass;
mod materials;
mod system;

use tracing_subscriber::EnvFilter;

fn main() -> cosmic::iced::Result {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("warn")),
        )
        .init();

    cosmic::applet::run::<app::App>(())
}
