//! Fluent components, theming, and native window APIs for Native Shell.

mod carousel;
pub mod controls;
mod dialog;
pub mod form;
pub mod globalization;
pub mod icons;
mod material;
pub mod math;
pub mod navigation_view;
mod text_input;
pub mod theme;
pub mod window;

use theme::FluentTheme;

pub use carousel::{CarouselSlide, carousel};
pub use dialog::{
    ContentDialogButton, DialogSettings, fluent_dialog, fluent_dialog_with_focus_return,
    fluent_dialog_with_settings,
};
pub use text_input::{TextInputOptions, text_input, text_input_in_field, text_input_with_focus};
