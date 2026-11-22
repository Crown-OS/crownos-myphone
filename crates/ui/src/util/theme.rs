//! Colors that follow the kit's theme as it changes.

use crownui::{
    kit::Theme,
    prelude::{Color, IntoProp, Runtime, Signal, bind},
};

/// A color property bound to one slot of `theme`.
pub fn tint(
    theme: Signal<Theme>,
    pick: impl Fn(&Theme) -> Color + 'static,
) -> impl IntoProp<Color> {
    bind(move |runtime: &mut Runtime| theme.with(runtime, &pick))
}

const SELECTED_WASH_FACTOR: f32 = 1.6;
const AVATAR_WASH_FACTOR: f32 = 0.24;

/// The wash behind a hovered row.
pub fn hover_wash(theme: &Theme) -> Color {
    theme.surface.hover
}

/// The stronger wash behind the chosen row of a list.
pub fn selected_wash(theme: &Theme) -> Color {
    theme.surface.hover.with_alpha_factor(SELECTED_WASH_FACTOR)
}

/// The disc behind an avatar's initials.
pub fn avatar_wash(theme: &Theme) -> Color {
    theme.accent.end.with_alpha_factor(AVATAR_WASH_FACTOR)
}
