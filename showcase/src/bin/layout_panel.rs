//! The LayoutPanel specimen: the WinUI Gallery LayoutPanel example.
//!
//! A 560 DIP wide LayoutPanel with a 1 DIP card stroke, 4 DIP corner radius
//! and 12 DIP padding hosts nine coloured `Border` children through the
//! Gallery's `FeaturedTileLayout`: the first child spans the available width
//! and the others pair into two columns. The options column switches between
//! `FeaturedTileLayout` and a vertical `StackLayout` and sets both layouts'
//! `Spacing` with a 0..24 slider (default 8, ticks of 2). LayoutPanel is a
//! `Panel`, not a `Control`: neither the panel nor either layout has a
//! template, visual states or animation, so every change relayouts
//! immediately.

use fluent_nsh::{
    controls::{
        BorderSettings, LayoutPanelLayout, LayoutPanelSettings, NonVirtualizingLayout,
        NonVirtualizingLayoutContext, RadioOption, SliderSettings, SliderSnapTo,
        SliderTickPlacement, StackLayout, TextBlockSettings, TextBlockStyle, TextWrapping,
        fluent_border, fluent_layout_panel, fluent_radio, fluent_radio_buttons, fluent_slider,
        fluent_text_block,
    },
    theme::{FluentTheme, Palette},
    window::{FluentAppOptions, FluentAppRoot, FluentWindowOptions, fluent_window, run_fluent_app},
};
use fluent_nsh_showcase::{specimen, specimen_theme};
use nsh_core::prelude::*;

/// The Gallery's `FeaturedTileLayout`: the first child spans the full width,
/// the remaining children are paired in two equal columns with `Spacing`
/// between the columns and between rows. An unbounded available width falls
/// back to 520 DIP.
#[derive(Clone)]
struct FeaturedTileLayout {
    spacing: Prop<f32>,
}

fn spacing_value(spacing: Prop<f32>) -> f32 {
    let spacing = spacing.get();
    if spacing.is_finite() {
        spacing.max(0.0)
    } else {
        0.0
    }
}

impl NonVirtualizingLayout for FeaturedTileLayout {
    fn measure(
        &self,
        context: &mut NonVirtualizingLayoutContext<'_>,
        available_size: Size<f32>,
    ) -> Size<f32> {
        let spacing = spacing_value(self.spacing);
        let count = context.children_count();
        let width = if available_size.width.is_infinite() {
            520.0
        } else {
            available_size.width.max(0.0)
        };
        let column_width = (width - spacing).max(0.0) / 2.0;
        if count == 0 {
            return Size::new(width, 0.0);
        }
        let first = context.measure_child(0, Size::new(width, f32::INFINITY));
        let mut total_height = first.height.max(0.0);
        let mut index = 1;
        while index < count {
            let first_in_row = context.measure_child(index, Size::new(column_width, f32::INFINITY));
            let second_in_row = if index + 1 < count {
                Some(context.measure_child(index + 1, Size::new(column_width, f32::INFINITY)))
            } else {
                None
            };
            let row_height = second_in_row
                .map(|second| first_in_row.height.max(second.height))
                .unwrap_or(first_in_row.height);
            total_height += spacing + row_height.max(0.0);
            index += 2;
        }
        Size::new(width, total_height)
    }

    fn arrange(
        &self,
        context: &mut NonVirtualizingLayoutContext<'_>,
        final_size: Size<f32>,
    ) -> Size<f32> {
        let spacing = spacing_value(self.spacing);
        let count = context.children_count();
        if count == 0 {
            return final_size;
        }
        let column_width = (final_size.width - spacing).max(0.0) / 2.0;
        let first_height = context.desired_size(0).height.max(0.0);
        context.arrange_child(
            0,
            Bounds::new(
                Point::new(0.0, 0.0),
                Size::new(final_size.width, first_height),
            ),
        );
        let mut y = first_height;
        let mut index = 1;
        while index < count {
            y += spacing;
            let first_height = context.desired_size(index).height.max(0.0);
            let second_height = if index + 1 < count {
                Some(context.desired_size(index + 1).height.max(0.0))
            } else {
                None
            };
            let row_height = second_height
                .map(|height| first_height.max(height))
                .unwrap_or(first_height);
            context.arrange_child(
                index,
                Bounds::new(Point::new(0.0, y), Size::new(column_width, row_height)),
            );
            if index + 1 < count {
                context.arrange_child(
                    index + 1,
                    Bounds::new(
                        Point::new(column_width + spacing, y),
                        Size::new(column_width, row_height),
                    ),
                );
            }
            y += row_height;
            index += 2;
        }
        Size::new(final_size.width, y)
    }
}

fn tile_text(label: &'static str, height: f32, palette: Palette) -> impl Element + Styled {
    fluent_border(
        BorderSettings::new()
            .background(palette.control_fill)
            .padding_all(12.0_f32)
            .corner_radius_all(4.0_f32),
        view().flex_col().justify_center().child(fluent_text_block(
            label,
            TextBlockSettings::new().foreground(palette.ink),
        )),
    )
    .h(px(height))
}

fn featured_tile(palette: Palette) -> impl Element + Styled {
    // WinUI's TextOnAccentFillColorSecondaryBrush is the primary on-accent ink
    // at reduced opacity in the regular themes and the same high-contrast ink
    // in high contrast; the palette carries the primary token.
    let secondary = if palette.high_contrast {
        palette.on_accent
    } else {
        palette.on_accent.opacity(0.8)
    };
    fluent_border(
        BorderSettings::new()
            .background(palette.accent_fill)
            .padding_all(16.0_f32)
            .corner_radius_all(4.0_f32),
        view()
            .flex_col()
            .justify_center()
            .child(fluent_text_block(
                "Featured item",
                TextBlockSettings::new()
                    .style(TextBlockStyle::BodyStrong)
                    .foreground(palette.on_accent),
            ))
            .child(fluent_text_block(
                "The first child spans the available width.",
                TextBlockSettings::new().foreground(secondary),
            )),
    )
    .h(px(96.0_f32))
}

fn caption(palette: Palette, label: &'static str) -> impl IntoElement {
    text(label).text_size(px(12.0)).text_color(palette.muted)
}

fn layout_radio(label: &'static str, use_featured: Signal<bool>, featured: bool) -> RadioOption {
    fluent_radio(
        label,
        computed(move || use_featured.get() == featured),
        false,
        move || use_featured.set(featured),
    )
}

#[component]
fn LayoutPanelSpecimen() -> impl IntoElement {
    let theme = specimen_theme();
    fluent_window(
        "main",
        "LayoutPanel",
        FluentWindowOptions::default(),
        theme,
        move || {
            let palette = FluentTheme::current().palette();

            let use_featured = signal(true);
            let spacing = signal(8.0_f64);
            let spacing_dips: Prop<f32> = computed(move || spacing.get().round() as f32).into();

            let featured = LayoutPanelLayout::new(FeaturedTileLayout {
                spacing: spacing_dips,
            });
            let stack =
                LayoutPanelLayout::from(StackLayout::new().vertical().spacing(spacing_dips));
            let layout = computed(move || {
                Some(if use_featured.get() {
                    featured.clone()
                } else {
                    stack.clone()
                })
            });

            let sample = fluent_layout_panel(
                LayoutPanelSettings::new()
                    .layout_prop(layout)
                    .padding_all(12.0_f32)
                    .border_brush(palette.section_border)
                    .border_thickness_all(1.0_f32)
                    .corner_radius_all(4.0_f32),
                |panel| {
                    panel
                        .child(featured_tile(palette))
                        .child(tile_text("Second", 72.0, palette))
                        .child(tile_text("Third (taller)", 92.0, palette))
                        .child(tile_text("Fourth", 80.0, palette))
                        .child(tile_text("Fifth", 64.0, palette))
                        .child(tile_text("Sixth (taller)", 88.0, palette))
                        .child(tile_text("Seventh", 68.0, palette))
                        .child(tile_text("Eighth", 76.0, palette))
                        .child(tile_text("Ninth (taller)", 96.0, palette))
                },
            )
            .label("LayoutPanel sample")
            .w_full()
            .max_w(px(560.0_f32));

            let sample_slot = view()
                .flex_col()
                .items_start()
                .w(px(560.0_f32))
                .max_w(px(560.0_f32))
                .child(sample);

            let options = view()
                .flex_col()
                .items_start()
                .w(px(220.0_f32))
                .gap(px(12.0))
                .child(fluent_radio_buttons(
                    "Layout",
                    [
                        layout_radio("Featured tile", use_featured, true),
                        layout_radio("Vertical stack", use_featured, false),
                    ],
                ))
                .child(fluent_slider(
                    "Spacing",
                    spacing,
                    SliderSettings::new()
                        .range(0.0, 24.0)
                        .step(2.0)
                        .tick_marks(2.0, SliderTickPlacement::Outside)
                        .snaps_to(SliderSnapTo::Ticks),
                    move |next| spacing.set(next),
                ))
                .child(
                    fluent_text_block(
                        "LayoutPanel also applies its BorderBrush, BorderThickness, CornerRadius, and Padding around the layout.",
                        TextBlockSettings::new().wrapping(TextWrapping::Wrap),
                    )
                    .w_full(),
                );

            specimen(
                view()
                    .flex_col()
                    .items_start()
                    .gap(px(24.0))
                    .child(
                        view()
                            .flex_col()
                            .items_start()
                            .gap(px(8.0))
                            .child(
                                text("LayoutPanel")
                                    .text_size(px(20.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(palette.ink),
                            )
                            .child(caption(
                                palette,
                                "Use a custom Layout with panel children: FeaturedTileLayout spans the first child and pairs the rest in two columns, while Vertical stack uses StackLayout. LayoutPanel has no animation, so layout and spacing changes apply immediately.",
                            )),
                    )
                    .child(
                        view()
                            .flex_row()
                            .items_start()
                            .gap(px(32.0))
                            .child(sample_slot)
                            .child(options),
                    ),
            )
            .into_element()
        },
    )
}

#[cfg(any(windows, target_os = "macos"))]
fn main() -> impl std::process::Termination {
    run_fluent_app(
        FluentAppRoot::of::<LayoutPanelSpecimen>(),
        FluentAppOptions {
            title: "LayoutPanel".to_owned(),
            app_id: "dev.fluent.nsh.showcase.layout_panel".to_owned(),
            size: (900, 700),
            ..Default::default()
        },
    )
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("This specimen runs on the Native Shell Windows and macOS backends.");
}
