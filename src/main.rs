// SPDX-License-Identifier: MIT

//! Mesmer Glass, a COSMIC panel applet: the settings of the glass that the Mesmerize compositor draws.

mod app;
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
