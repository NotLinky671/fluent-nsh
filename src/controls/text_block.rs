//! WinUI's `TextBlock`: read-only text with Fluent typography roles, wrapping,
//! trimming and optional selection, laid out by NSH's native text engine.
//!
//! `TextBlock` has no interaction states and no animation of its own: WinUI's
//! `TextBlock` has no template visual states or theme transitions, and NSH's
//! text node has none either. Changing a reactive property repaints the new
//! text on the next frame; there is no transition to sample. The Windows
//! probe confirms this (see `docs/controls/text-block.md`).

use nsh_core::prelude::*;
use nsh_core::{EllipsizeMode, LineHeight};

use crate::theme::FluentTheme;

/// WinUI `TextWrapping`: how lines break when the text is wider than its slot.
///
/// This is a built style, not a signal: rebuild the element to change it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextWrapping {
    /// No wrapping. Text past the slot is clipped, or trimmed when
    /// [`TextTrimming`] asks for an ellipsis.
    #[default]
    NoWrap,
    /// Break at word boundaries, and inside a word when it cannot fit.
    Wrap,
    /// Like [`TextWrapping::Wrap`]. NSH 0.11.1 has no independent
    /// whole-word-only mode (see the known deviations in the component doc).
    WrapWholeWords,
}

/// WinUI `TextTrimming`: what happens to text that does not fit in the shown
/// lines.
///
/// Reactive: NSH binds the overflow mode directly.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextTrimming {
    /// No ellipsis. Text is clipped at the line/slot edge.
    #[default]
    None,
    /// Cut mid-word with a trailing ellipsis.
    CharacterEllipsis,
    /// Also cut with a trailing ellipsis; NSH trims by character, not by whole
    /// word (see the known deviations in the component doc).
    WordEllipsis,
    /// Clip without an ellipsis.
    Clip,
}

/// WinUI `TextAlignment`: horizontal alignment of each line in the text slot.
///
/// This is a built style, not a signal: rebuild the element to change it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextAlignment {
    /// Lines start at the left edge.
    #[default]
    Left,
    /// Lines are centred.
    Center,
    /// Lines end at the right edge.
    Right,
    /// Lines are justified to both edges.
    Justify,
}

/// WinUI `FontStyle`: the slant of the glyphs.
///
/// This is a built style, not a signal: rebuild the element to change it.
/// WinUI's `Oblique` is not available in NSH 0.11.1.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FontStyle {
    /// Upright glyphs.
    #[default]
    Normal,
    /// Slanted glyphs.
    Italic,
}

/// The named WinUI text styles from `TextBlock_themeresources.xaml`.
///
/// A style supplies the same defaults a XAML `Style` setter would; setting a
/// property on [`TextBlockSettings`] overrides the style's value for that
/// property, as a local value wins over a style setter in XAML.
/// [`TextBlockStyle::Default`] is the raw `TextBlock`: 14 DIP, Normal weight,
/// no wrapping, no trimming.
///
/// Like a XAML `Style`, this is chosen when the element is built; change it by
/// rebuilding rather than binding it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextBlockStyle {
    /// No named style: the raw `TextBlock` defaults (14 DIP Regular, `NoWrap`,
    /// `TextTrimming::None`).
    #[default]
    Default,
    /// `CaptionTextBlockStyle`: 12 DIP Regular, wraps, character ellipsis.
    Caption,
    /// `BodyTextBlockStyle`: 14 DIP Regular, wraps, character ellipsis.
    Body,
    /// `BodyStrongTextBlockStyle`: 14 DIP Semibold, wraps, character ellipsis.
    BodyStrong,
    /// `BodyLargeTextBlockStyle`: 18 DIP Regular, wraps, character ellipsis.
    BodyLarge,
    /// `BodyLargeStrongTextBlockStyle`: 18 DIP Semibold, wraps, character ellipsis.
    BodyLargeStrong,
    /// `SubtitleTextBlockStyle`: 20 DIP Semibold, wraps, character ellipsis.
    Subtitle,
    /// `TitleTextBlockStyle`: 28 DIP Semibold, wraps, character ellipsis.
    Title,
    /// `TitleLargeTextBlockStyle`: 40 DIP Semibold, wraps, character ellipsis.
    TitleLarge,
    /// `DisplayTextBlockStyle`: 68 DIP Semibold, wraps, character ellipsis.
    Display,
}

impl TextBlockStyle {
    /// `FontSize` set by this style in DIPs, or the raw `TextBlock` default (14).
    pub const fn font_size(self) -> f32 {
        match self {
            Self::Default => 14.0,
            Self::Caption => 12.0,
            Self::Body | Self::BodyStrong => 14.0,
            Self::BodyLarge | Self::BodyLargeStrong => 18.0,
            Self::Subtitle => 20.0,
            Self::Title => 28.0,
            Self::TitleLarge => 40.0,
            Self::Display => 68.0,
        }
    }

    /// `FontWeight` set by this style. `BaseTextBlockStyle` is Semibold; the
    /// Caption, Body and BodyLarge styles reset it to Normal.
    pub const fn font_weight(self) -> FontWeight {
        match self {
            Self::Default | Self::Caption | Self::Body | Self::BodyLarge => FontWeight::NORMAL,
            _ => FontWeight::SEMIBOLD,
        }
    }

    /// `TextWrapping` set by this style. The Base style wraps; the raw
    /// `TextBlock` does not.
    pub const fn wrapping(self) -> TextWrapping {
        match self {
            Self::Default => TextWrapping::NoWrap,
            _ => TextWrapping::Wrap,
        }
    }

    /// `TextTrimming` set by this style. The Base style trims with a character
    /// ellipsis; the raw `TextBlock` does not trim.
    pub const fn trimming(self) -> TextTrimming {
        match self {
            Self::Default => TextTrimming::None,
            _ => TextTrimming::CharacterEllipsis,
        }
    }

    /// Whether the style sets `OpticalMarginAlignment="TrimSideBearings"`:
    /// BodyLarge, BodyLargeStrong, Subtitle, Title, TitleLarge and Display do.
    ///
    /// Informational only: NSH 0.11.1 has no optical-margin alignment, so
    /// [`fluent_text_block`] does not apply this to the laid-out text. It is
    /// kept so the typography table can be compared with the WinUI resource.
    pub const fn trims_side_bearings(self) -> bool {
        matches!(
            self,
            Self::BodyLarge
                | Self::BodyLargeStrong
                | Self::Subtitle
                | Self::Title
                | Self::TitleLarge
                | Self::Display
        )
    }
}

/// WinUI `TextBlock`'s properties.
///
/// The reactive properties are [`Prop`]s (or take anything convertible to
/// one): the text, font size, font family, foreground, trimming, max lines,
/// line height, character spacing, padding and selection colour. NSH 0.11.1
/// applies font weight, font style, wrapping and alignment as built styles,
/// so those are plain values here; rebuild the element to change them.
///
/// ```ignore
/// use fluent_nsh::controls::{TextBlockSettings, TextBlockStyle, fluent_text_block};
/// use nsh_core::prelude::*;
///
/// let title = fluent_text_block("Settings", TextBlockSettings::new().style(TextBlockStyle::Title));
/// let body = fluent_text_block("Changes apply to this device.", TextBlockSettings::new().style(TextBlockStyle::Body));
/// ```
#[derive(Clone, Copy, Debug)]
pub struct TextBlockSettings {
    /// The named WinUI text style. Defaults to [`TextBlockStyle::Default`],
    /// the raw `TextBlock` (14 DIP Regular, `NoWrap`, no trimming).
    pub style: TextBlockStyle,
    /// `FontSize` in DIPs. Overrides the style's size when set. Reactive.
    pub font_size: Option<Prop<f32>>,
    /// `FontWeight`. Overrides the style's weight when set. Static: rebuild
    /// to change it.
    pub font_weight: Option<FontWeight>,
    /// `FontFamily`. `None` keeps the inherited font (the Fluent window sets
    /// `Segoe UI`). Reactive.
    pub font_family: Option<Prop<SharedString>>,
    /// `FontStyle`. Defaults to [`FontStyle::Normal`], which is set
    /// explicitly so an italic ancestor cannot slant the glyphs. Static.
    pub font_style: FontStyle,
    /// `Foreground`. `None` uses the theme's primary text colour
    /// ([`Palette::ink`](crate::theme::Palette::ink)), which follows light,
    /// dark and high contrast. Reactive.
    pub foreground: Option<Prop<AdaptiveColor>>,
    /// `TextWrapping`. `None` uses the style's wrapping (`NoWrap` for the raw
    /// TextBlock, `Wrap` for every named style). Static.
    pub wrapping: Option<TextWrapping>,
    /// `TextTrimming`. `None` uses the style's trimming (`None` for the raw
    /// TextBlock, `CharacterEllipsis` for every named style). Reactive.
    pub trimming: Option<Prop<TextTrimming>>,
    /// `TextAlignment`. Defaults to [`TextAlignment::Left`]. Static.
    pub alignment: TextAlignment,
    /// `MaxLines`: the number of lines shown before trimming or clipping; `0`
    /// means no limit (WinUI's Auto). Reactive.
    pub max_lines: Prop<u32>,
    /// `LineHeight` in DIPs; `0` (or anything not positive and finite) means
    /// the natural line height. Reactive.
    pub line_height: Prop<f64>,
    /// `CharacterSpacing`, in 1/1000 of the font size (WinUI's unit). `0` is
    /// normal spacing. Reactive.
    pub character_spacing: Prop<f64>,
    /// `Padding` in DIPs, one value per edge. Reactive.
    pub padding: Prop<Edges<f32>>,
    /// `IsTextSelectionEnabled`: the user can drag-select and copy the text
    /// (via the context menu). Static. `false` is set explicitly, so the
    /// block stays out of a selectable ancestor's shared selection.
    pub selectable: bool,
    /// `SelectionHighlightColor`: the highlight drawn behind selected text.
    /// `None` keeps NSH's platform selection colour. NSH takes a single
    /// concrete colour here (not an adaptive pair). Reactive.
    pub selection_color: Option<Prop<Hsla>>,
}

impl Default for TextBlockSettings {
    fn default() -> Self {
        Self {
            style: TextBlockStyle::Default,
            font_size: None,
            font_weight: None,
            font_family: None,
            font_style: FontStyle::Normal,
            foreground: None,
            wrapping: None,
            trimming: None,
            alignment: TextAlignment::Left,
            max_lines: Prop::from(0_u32),
            line_height: Prop::from(0.0_f64),
            character_spacing: Prop::from(0.0_f64),
            padding: Prop::from(Edges::all(0.0_f32)),
            selectable: false,
            selection_color: None,
        }
    }
}

impl TextBlockSettings {
    /// WinUI's defaults: the raw `TextBlock` style (14 DIP Regular, no
    /// wrapping, no trimming), Left alignment, no line limit, natural line
    /// height, normal character spacing, no padding, selection off.
    pub fn new() -> Self {
        Self::default()
    }

    /// Select a named WinUI text style; see [`TextBlockStyle`].
    pub fn style(mut self, style: TextBlockStyle) -> Self {
        self.style = style;
        self
    }

    /// `FontSize` in DIPs, overriding the style's size.
    pub fn font_size(mut self, size: impl Into<Prop<f32>>) -> Self {
        self.font_size = Some(size.into());
        self
    }

    /// `FontWeight`, overriding the style's weight. Static.
    pub fn font_weight(mut self, weight: FontWeight) -> Self {
        self.font_weight = Some(weight);
        self
    }

    /// `FontWeight="SemiBold"`.
    pub fn semibold(self) -> Self {
        self.font_weight(FontWeight::SEMIBOLD)
    }

    /// `FontFamily`. Reactive.
    pub fn font_family(mut self, family: impl Into<Prop<SharedString>>) -> Self {
        self.font_family = Some(family.into());
        self
    }

    /// `FontStyle`. Static.
    pub fn font_style(mut self, style: FontStyle) -> Self {
        self.font_style = style;
        self
    }

    /// `FontStyle="Italic"`.
    pub fn italic(self) -> Self {
        self.font_style(FontStyle::Italic)
    }

    /// `Foreground`, overriding the theme's primary text colour. Reactive.
    pub fn foreground(mut self, color: impl Into<Prop<AdaptiveColor>>) -> Self {
        self.foreground = Some(color.into());
        self
    }

    /// `TextWrapping`, overriding the style's wrapping. Static.
    pub fn wrapping(mut self, wrapping: TextWrapping) -> Self {
        self.wrapping = Some(wrapping);
        self
    }

    /// `TextTrimming`, overriding the style's trimming. Reactive.
    pub fn trimming(mut self, trimming: impl Into<Prop<TextTrimming>>) -> Self {
        self.trimming = Some(trimming.into());
        self
    }

    /// `TextAlignment`. Static.
    pub fn alignment(mut self, alignment: TextAlignment) -> Self {
        self.alignment = alignment;
        self
    }

    /// `MaxLines`; `0` shows every line. Reactive.
    pub fn max_lines(mut self, lines: impl Into<Prop<u32>>) -> Self {
        self.max_lines = lines.into();
        self
    }

    /// `LineHeight` in DIPs; `0` means the natural line height. Reactive.
    pub fn line_height(mut self, line_height: impl Into<Prop<f64>>) -> Self {
        self.line_height = line_height.into();
        self
    }

    /// `CharacterSpacing` in 1/1000 of the font size. Reactive.
    pub fn character_spacing(mut self, spacing: impl Into<Prop<f64>>) -> Self {
        self.character_spacing = spacing.into();
        self
    }

    /// `Padding` in DIPs, `[top, right, bottom, left]` or `Edges::all(..)`.
    pub fn padding(mut self, padding: impl Into<Prop<Edges<f32>>>) -> Self {
        self.padding = padding.into();
        self
    }

    /// `Padding` on every edge in DIPs.
    pub fn padding_all(self, padding: f32) -> Self {
        self.padding(Edges::all(padding))
    }

    /// `IsTextSelectionEnabled`. Static.
    pub fn selectable(mut self, selectable: bool) -> Self {
        self.selectable = selectable;
        self
    }

    /// `SelectionHighlightColor`. Reactive.
    pub fn selection_color(mut self, color: impl Into<Prop<Hsla>>) -> Self {
        self.selection_color = Some(color.into());
        self
    }
}

/// The `MaxLines` value NSH needs for a combination of wrapping, `MaxLines`
/// and whether the text contains an explicit line break.
///
/// WinUI counts every line — lines produced by wrapping and lines ended by
/// an explicit newline — against `MaxLines`, and `0` means no limit. NSH
/// 0.11.1 keeps `no_wrap` only while no positive line limit is set
/// (`nsh-core-0.11.1/src/core/text.rs:399`: `no_wrap: max_lines == 0 &&
/// no_wrap.unwrap_or(false)`), and only a positive limit makes its layout
/// trim at the slot edge. Two consequences shape this mapping:
///
/// * A `NoWrap` block without any explicit line break can only ever show one
///   line, so handing `1` to NSH is exact for every `MaxLines` value. It is
///   also the only way NSH clamps and ellipsizes a nowrap line at the slot
///   width: with `0`, NSH measures the paragraph at its natural width
///   (1099 px for the probe sentence in a 340 DIP slot) and neither trims nor
///   stays inside the slot.
/// * Once the text has explicit line breaks, `MaxLines` must pass through
///   unchanged: `0` shows every hard line, and a positive limit counts the
///   hard lines the way WinUI does. (NSH's emergency word wrapping re-enters
///   when a positive limit is combined with `NoWrap`; a `NoWrap` hard line
///   longer than the slot can wrap instead of being cut — the measured NSH
///   0.9.0 limitation recorded in the known deviations.)
pub(crate) fn effective_line_count(
    wrapping: TextWrapping,
    max_lines: u32,
    has_explicit_break: bool,
) -> u32 {
    match wrapping {
        TextWrapping::NoWrap if !has_explicit_break => 1,
        _ => max_lines,
    }
}

/// Whether NSH's text engine treats `text` as several hard lines
/// (`nsh-platform-windows-0.11.1/src/text.rs`).
pub(crate) fn has_explicit_line_break(text: &str) -> bool {
    text.contains(['\n', '\r', '\u{2029}'])
}

/// The NSH overflow mode for a WinUI trimming mode. Both ellipsis modes
/// produce a trailing ellipsis; NSH 0.11.1 has no word-boundary trimming.
pub(crate) fn ellipsize_mode(trimming: TextTrimming) -> EllipsizeMode {
    match trimming {
        TextTrimming::CharacterEllipsis | TextTrimming::WordEllipsis => EllipsizeMode::Tail,
        TextTrimming::None | TextTrimming::Clip => EllipsizeMode::Clip,
    }
}

/// WinUI `CharacterSpacing` (1/1000 em) as DIPs: `spacing / 1000 * font_size`.
pub(crate) fn letter_spacing_dips(character_spacing: f64, font_size: f32) -> f32 {
    if character_spacing.is_finite() {
        (character_spacing / 1000.0 * f64::from(font_size)) as f32
    } else {
        0.0
    }
}

/// `LineHeight` in DIPs that NSH should apply, or `0` for the natural line
/// height. WinUI treats `0` (Auto) and negative values as unset; non-finite
/// values are ignored here rather than poisoning the layout.
pub(crate) fn explicit_line_height(line_height: f64) -> f32 {
    if line_height.is_finite() && line_height > 0.0 {
        line_height as f32
    } else {
        0.0
    }
}

/// A WinUI `TextBlock`: read-only text with the Fluent typography roles and
/// the wrapping, trimming, spacing and selection options of the XAML control.
///
/// `content` is the text, typically a `&'static str` or a `Prop<SharedString>`
/// so it can follow a signal. `settings` selects a named [`TextBlockStyle`]
/// and any per-property overrides.
///
/// The returned text is one non-focusable UIA `Text` node, or a selectable
/// text node when [`TextBlockSettings::selectable`] is set. Inline runs
/// (`Run`, `Span`, `LineBreak`) are not exposed in this version: the block
/// renders one paragraph from the supplied content. The element is otherwise
/// a normal NSH element, so layout, tooltips and the accessible name can be
/// composed on the returned value.
///
/// ```ignore
/// use fluent_nsh::controls::{TextBlockSettings, TextBlockStyle, fluent_text_block};
///
/// // TitleTextBlockStyle: 28 DIP Semibold, wraps, character ellipsis.
/// let title = fluent_text_block("Account settings", TextBlockSettings::new().style(TextBlockStyle::Title));
/// // A custom single line: italic, letter-spaced, trimmed with an ellipsis.
/// let mono = fluent_text_block(
///     "Registration succeeded",
///     TextBlockSettings::new()
///         .font_size(24.0)
///         .italic()
///         .character_spacing(200.0)
///         .wrapping(TextWrapping::NoWrap)
///         .trimming(TextTrimming::CharacterEllipsis),
/// );
/// ```
pub fn fluent_text_block(
    content: impl Into<Prop<SharedString>>,
    settings: TextBlockSettings,
) -> impl Element + Styled {
    let content = content.into();
    let palette = FluentTheme::current().palette();

    let TextBlockSettings {
        style,
        font_size,
        font_weight,
        font_family,
        font_style,
        foreground,
        wrapping,
        trimming,
        alignment,
        max_lines,
        line_height,
        character_spacing,
        padding,
        selectable,
        selection_color,
    } = settings;

    let font_size = font_size.unwrap_or_else(|| Prop::from(style.font_size()));
    let font_weight = font_weight.unwrap_or_else(|| style.font_weight());
    let wrapping = wrapping.unwrap_or_else(|| style.wrapping());
    let trimming = trimming.unwrap_or_else(|| Prop::from(style.trimming()));

    let line_source = content;
    let mut text = text(content)
        .text_size(move || px(font_size.get()))
        .text_color(move || match foreground {
            Some(color) => color.get(),
            None => palette.ink,
        })
        .font_weight(font_weight)
        .line_height(move || {
            let height = explicit_line_height(line_height.get());
            if height > 0.0 {
                LineHeight::Points(px(height))
            } else {
                LineHeight::Normal
            }
        })
        .letter_spacing(move || {
            AbsoluteLength::Points(px(letter_spacing_dips(
                character_spacing.get(),
                font_size.get(),
            )))
        })
        .number_of_lines(move || {
            effective_line_count(
                wrapping,
                max_lines.get(),
                has_explicit_line_break(&line_source.get()),
            )
        })
        .text_overflow(move || ellipsize_mode(trimming.get()))
        .pt(move || px(padding.get().top))
        .pr(move || px(padding.get().right))
        .pb(move || px(padding.get().bottom))
        .pl(move || px(padding.get().left));

    // Wrapping is a built style in NSH: set it explicitly so an inherited
    // no-wrap (or wrap) style from an ancestor cannot leak into the block.
    text = match wrapping {
        TextWrapping::NoWrap => text.whitespace_nowrap(),
        TextWrapping::Wrap | TextWrapping::WrapWholeWords => text.whitespace_normal(),
    };

    text = match alignment {
        TextAlignment::Left => text.text_left(),
        TextAlignment::Center => text.text_center(),
        TextAlignment::Right => text.text_right(),
        TextAlignment::Justify => text.text_justify(),
    };

    if let Some(family) = font_family {
        text = text.font_family(move || family.get());
    }
    // Both styles are set explicitly: NSH's `.italic()` only ever turns slant
    // on, and `.select_text()` only ever turns selection on. Without a reset
    // a Normal block inside an italic ancestor stays italic, and a
    // non-selectable block inside a selectable ancestor stays selectable.
    // NSH exposes the reset as the Tailwind `not-italic` utility (font-style:
    // normal) and as `.select_none()` (user-select: none).
    text = match font_style {
        FontStyle::Italic => text.italic(),
        FontStyle::Normal => text.app_class(Some("not-italic".into())),
    };
    text = if selectable {
        text.select_text()
    } else {
        text.select_none()
    };
    if let Some(color) = selection_color {
        text = text.selection_color(color);
    }

    text
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMED: [TextBlockStyle; 9] = [
        TextBlockStyle::Caption,
        TextBlockStyle::Body,
        TextBlockStyle::BodyStrong,
        TextBlockStyle::BodyLarge,
        TextBlockStyle::BodyLargeStrong,
        TextBlockStyle::Subtitle,
        TextBlockStyle::Title,
        TextBlockStyle::TitleLarge,
        TextBlockStyle::Display,
    ];

    #[test]
    fn the_raw_text_block_is_14_regular_unwrapped_and_untrimmed() {
        let style = TextBlockStyle::Default;
        assert_eq!(style.font_size(), 14.0);
        assert_eq!(style.font_weight(), FontWeight::NORMAL);
        assert_eq!(style.wrapping(), TextWrapping::NoWrap);
        assert_eq!(style.trimming(), TextTrimming::None);
        assert!(!style.trims_side_bearings());
    }

    #[test]
    fn style_sizes_weights_and_optical_alignment_match_winui_resources() {
        // TextBlock_themeresources.xaml, upstream 144a053.
        let expected: [(TextBlockStyle, f32, FontWeight, bool); 9] = [
            (TextBlockStyle::Caption, 12.0, FontWeight::NORMAL, false),
            (TextBlockStyle::Body, 14.0, FontWeight::NORMAL, false),
            (
                TextBlockStyle::BodyStrong,
                14.0,
                FontWeight::SEMIBOLD,
                false,
            ),
            (TextBlockStyle::BodyLarge, 18.0, FontWeight::NORMAL, true),
            (
                TextBlockStyle::BodyLargeStrong,
                18.0,
                FontWeight::SEMIBOLD,
                true,
            ),
            (TextBlockStyle::Subtitle, 20.0, FontWeight::SEMIBOLD, true),
            (TextBlockStyle::Title, 28.0, FontWeight::SEMIBOLD, true),
            (TextBlockStyle::TitleLarge, 40.0, FontWeight::SEMIBOLD, true),
            (TextBlockStyle::Display, 68.0, FontWeight::SEMIBOLD, true),
        ];
        for (style, size, weight, trim) in expected {
            assert_eq!(style.font_size(), size, "{style:?} size");
            assert_eq!(style.font_weight(), weight, "{style:?} weight");
            assert_eq!(style.trims_side_bearings(), trim, "{style:?} optical");
        }
    }

    #[test]
    fn every_named_style_wraps_and_shows_a_character_ellipsis() {
        for style in NAMED {
            assert_eq!(style.wrapping(), TextWrapping::Wrap, "{style:?}");
            assert_eq!(
                style.trimming(),
                TextTrimming::CharacterEllipsis,
                "{style:?}"
            );
            // BaseTextBlockStyle also sets the LaTeX-style line bounds and the
            // MaxHeight stacking strategy; NSH has no equivalent property for
            // either, and both are documented as deviations.
            assert_eq!(style.font_weight().0 % 100, 0);
        }
    }

    #[test]
    fn a_no_wrap_block_without_hard_breaks_is_one_line_for_every_max_lines() {
        // There is no soft wrap to count, and NSH only clamps a nowrap line
        // at its slot through the single-line layout.
        for max_lines in [0, 1, 2, 7] {
            assert_eq!(
                effective_line_count(TextWrapping::NoWrap, max_lines, false),
                1
            );
        }
    }

    #[test]
    fn wrapping_modes_count_hard_breaks_through_max_lines() {
        // Explicit newlines are lines of their own: 0 shows all of them and
        // a positive limit cuts after that many, NoWrap included.
        for wrapping in [
            TextWrapping::NoWrap,
            TextWrapping::Wrap,
            TextWrapping::WrapWholeWords,
        ] {
            for max_lines in [0, 1, 2, 7] {
                assert_eq!(effective_line_count(wrapping, max_lines, true), max_lines);
            }
        }
    }

    #[test]
    fn explicit_line_breaks_are_the_ones_nsh_counts() {
        assert!(!has_explicit_line_break("single line, no hard break"));
        assert!(has_explicit_line_break("first\nsecond"));
        assert!(has_explicit_line_break("first\r\nsecond"));
        assert!(has_explicit_line_break("first\u{2029}second"));
    }

    #[test]
    fn ellipsis_trimming_maps_to_tail_and_clip_modes_to_clip() {
        assert_eq!(
            ellipsize_mode(TextTrimming::CharacterEllipsis),
            EllipsizeMode::Tail
        );
        // NSH 0.11.1 trims characters, never whole words: WordEllipsis has no
        // word-boundary equivalent and is documented as a known deviation.
        assert_eq!(
            ellipsize_mode(TextTrimming::WordEllipsis),
            EllipsizeMode::Tail
        );
        assert_eq!(ellipsize_mode(TextTrimming::None), EllipsizeMode::Clip);
        assert_eq!(ellipsize_mode(TextTrimming::Clip), EllipsizeMode::Clip);
    }

    #[test]
    fn character_spacing_is_thousandths_of_the_font_size() {
        // The Gallery's example: CharacterSpacing=200 over FontSize=24.
        assert_eq!(letter_spacing_dips(200.0, 24.0), 4.8);
        assert_eq!(letter_spacing_dips(0.0, 14.0), 0.0);
        assert_eq!(letter_spacing_dips(-100.0, 14.0), -1.4);
        assert_eq!(letter_spacing_dips(f64::NAN, 14.0), 0.0);
        assert_eq!(letter_spacing_dips(f64::INFINITY, 14.0), 0.0);
    }

    #[test]
    fn zero_negative_and_non_finite_line_heights_are_natural() {
        assert_eq!(explicit_line_height(0.0), 0.0);
        assert_eq!(explicit_line_height(-4.0), 0.0);
        assert_eq!(explicit_line_height(f64::NAN), 0.0);
        assert_eq!(explicit_line_height(f64::INFINITY), 0.0);
        assert_eq!(explicit_line_height(22.75), 22.75);
    }

    #[test]
    fn defaults_are_the_raw_style_with_no_overrides() {
        let runtime = nsh_core::element::Runtime::default();
        let _entered = runtime.enter();
        let s = TextBlockSettings::new();
        assert_eq!(s.max_lines.get_untracked(), 0);
        assert_eq!(s.line_height.get_untracked(), 0.0);
        assert_eq!(s.character_spacing.get_untracked(), 0.0);
        assert_eq!(s.padding.get_untracked(), Edges::all(0.0_f32));
        assert_eq!(s.style, TextBlockStyle::Default);
        assert!(s.font_size.is_none());
        assert!(s.font_weight.is_none());
        assert!(s.font_family.is_none());
        assert_eq!(s.font_style, FontStyle::Normal);
        assert!(s.foreground.is_none());
        assert!(s.wrapping.is_none());
        assert!(s.trimming.is_none());
        assert_eq!(s.alignment, TextAlignment::Left);
        assert!(!s.selectable);
        assert!(s.selection_color.is_none());
    }

    #[test]
    fn builder_overrides_are_stored_without_replacing_the_style() {
        let runtime = nsh_core::element::Runtime::default();
        let _entered = runtime.enter();
        let s = TextBlockSettings::new()
            .style(TextBlockStyle::Title)
            .font_size(30.0)
            .italic()
            .semibold()
            .wrapping(TextWrapping::NoWrap)
            .trimming(TextTrimming::WordEllipsis)
            .alignment(TextAlignment::Justify)
            .max_lines(2_u32)
            .line_height(36.0)
            .character_spacing(100.0)
            .padding(Edges::all(4.0_f32))
            .selectable(true)
            .selection_color(hsla(0.08, 1.0, 0.5, 1.0));
        assert_eq!(s.style, TextBlockStyle::Title);
        assert_eq!(s.font_size.unwrap().get_untracked(), 30.0);
        assert_eq!(s.font_weight, Some(FontWeight::SEMIBOLD));
        assert_eq!(s.font_style, FontStyle::Italic);
        assert_eq!(s.wrapping, Some(TextWrapping::NoWrap));
        assert_eq!(
            s.trimming.unwrap().get_untracked(),
            TextTrimming::WordEllipsis
        );
        assert_eq!(s.alignment, TextAlignment::Justify);
        assert_eq!(s.max_lines.get_untracked(), 2);
        assert_eq!(s.line_height.get_untracked(), 36.0);
        assert_eq!(s.character_spacing.get_untracked(), 100.0);
        assert_eq!(s.padding.get_untracked(), Edges::all(4.0_f32));
        assert!(s.selectable);
        assert!(s.selection_color.is_some());
        // The style is only a preset; the explicit overrides win.
        assert_eq!(
            s.wrapping.unwrap_or_else(|| s.style.wrapping()),
            TextWrapping::NoWrap
        );
        assert_eq!(
            s.font_weight.unwrap_or_else(|| s.style.font_weight()),
            FontWeight::SEMIBOLD
        );
    }

    #[test]
    fn settings_are_copy_so_a_showcase_can_keep_a_template() {
        fn assert_copy<T: Copy>() {}
        assert_copy::<TextBlockSettings>();
        assert_copy::<TextBlockStyle>();
        assert_copy::<TextWrapping>();
    }
}
