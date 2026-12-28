//! WinUI's `TextBox`: the general-purpose text editor, with an optional
//! header, a placeholder, the template's trailing DeleteButton, multi-line
//! growth, a length limit and the text styling WinUI exposes as properties.
//!
//! Like the rest of Fluent's controlled fields, the caller owns the text. A
//! user edit proposes its new text through `change` and the caller writes
//! accepted text back to the signal; a rejected proposal is redrawn from the
//! signal on the next frame. Programmatic signal writes update the editor
//! without invoking `change`. See `docs/controls/text-box.md` for the known
//! deviations from WinUI.

use std::rc::Rc;

use super::text_block::FontStyle;
use super::text_field::{FieldText, HelperButton, button, fluent_glyph, text_field};
use nsh_core::element::after_render;
use nsh_core::element::{input, text as text_label};
use nsh_core::prelude::*;

use crate::theme::FluentTheme;

/// `TextControlThemeMinWidth`.
const MIN_WIDTH: f32 = 64.0;
/// The header row's `TextControlTopHeaderMargin` bottom.
const HEADER_GAP: f32 = 8.0;
/// `TextControlThemePadding` right.
const TEXT_INSET: f32 = 6.0;
/// `TextControlDeleteButton` column, shown by the template's `ButtonVisible`.
const CLEAR_WIDTH: f32 = 30.0;
/// `DeleteButton`'s right margin inside the border.
const CLEAR_MARGIN: f32 = 4.0;
/// The clear column plus its margin, so the text never runs under it.
const CLEAR_INSET: f32 = CLEAR_WIDTH + CLEAR_MARGIN;
/// `ControlContentThemeFontSize`.
const DEFAULT_FONT_SIZE: f32 = 14.0;

/// The WinUI `TextBox` properties beyond `Header` and `Text`.
///
/// Every setting is a [`Prop`], so it can be pinned or follow a signal, except
/// the ones WinUI also treats as built structure: `multiline` and
/// `font_style` need the element rebuilt to change.
#[derive(Clone, Copy, Debug)]
pub struct TextBoxSettings {
    /// `PlaceholderText`: shown while the text is empty.
    pub placeholder: Prop<SharedString>,
    /// `AcceptsReturn`/`TextWrapping=Wrap`: grow into multiple wrapped lines.
    /// Static; `false` is a single line that clips horizontally.
    pub multiline: bool,
    /// `MaxLength`; zero means unlimited.
    pub max_length: Prop<u32>,
    /// `IsReadOnly`: the text is selectable and copyable but not editable.
    pub readonly: Prop<bool>,
    /// `IsEnabled`.
    pub disabled: Prop<bool>,
    /// `IsSpellCheckEnabled`. Defaults on, as in WinUI.
    pub spell_check: Prop<bool>,
    /// `SelectionHighlightColor`. `None` keeps the theme's focus accent.
    pub selection_color: Option<Prop<Hsla>>,
    /// `FontSize`. Defaults to 14 DIP; a larger size grows the field to fit.
    pub font_size: Prop<f32>,
    /// `FontFamily`. `None` keeps the shell's inherited family.
    pub font_family: Option<Prop<SharedString>>,
    /// `FontStyle`. Static.
    pub font_style: FontStyle,
    /// `CharacterSpacing` (1/1000 em).
    pub character_spacing: Prop<f64>,
    /// `Foreground`. `None` uses the theme's primary text colour.
    pub foreground: Option<Prop<AdaptiveColor>>,
    /// The field's minimum width; `TextControlThemeMinWidth` by default.
    pub min_width: Prop<f32>,
    /// An explicit accessible name for a field that has no visible header of
    /// its own (the ColorPicker channel boxes name themselves by the label
    /// beside them). `None` keeps the header-or-placeholder default.
    pub accessibility_label: Option<Prop<SharedString>>,
}

impl Default for TextBoxSettings {
    fn default() -> Self {
        Self {
            placeholder: Prop::from(SharedString::default()),
            multiline: false,
            max_length: Prop::from(0_u32),
            readonly: Prop::from(false),
            disabled: Prop::from(false),
            spell_check: Prop::from(true),
            selection_color: None,
            font_size: Prop::from(DEFAULT_FONT_SIZE),
            font_family: None,
            font_style: FontStyle::Normal,
            character_spacing: Prop::from(0.0_f64),
            foreground: None,
            min_width: Prop::from(MIN_WIDTH),
            accessibility_label: None,
        }
    }
}

impl TextBoxSettings {
    /// WinUI's defaults: no placeholder, a single editable line, no length
    /// limit, 14 DIP regular text, spell checking on.
    pub fn new() -> Self {
        Self::default()
    }

    /// `PlaceholderText`.
    pub fn placeholder(mut self, placeholder: impl Into<Prop<SharedString>>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// `AcceptsReturn` with wrapping: the editor grows line by line.
    pub fn multiline(mut self, multiline: bool) -> Self {
        self.multiline = multiline;
        self
    }

    /// `MaxLength`; zero means unlimited.
    pub fn max_length(mut self, max_length: impl Into<Prop<u32>>) -> Self {
        self.max_length = max_length.into();
        self
    }

    /// `IsReadOnly`.
    pub fn readonly(mut self, readonly: impl Into<Prop<bool>>) -> Self {
        self.readonly = readonly.into();
        self
    }

    /// `IsEnabled`.
    pub fn disabled(mut self, disabled: impl Into<Prop<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /// `IsSpellCheckEnabled`.
    pub fn spell_check(mut self, spell_check: impl Into<Prop<bool>>) -> Self {
        self.spell_check = spell_check.into();
        self
    }

    /// `SelectionHighlightColor`. NSH takes a single concrete colour here (not
    /// an adaptive pair).
    pub fn selection_color(mut self, color: impl Into<Prop<Hsla>>) -> Self {
        self.selection_color = Some(color.into());
        self
    }

    /// `FontSize`.
    pub fn font_size(mut self, font_size: impl Into<Prop<f32>>) -> Self {
        self.font_size = font_size.into();
        self
    }

    /// `FontFamily`.
    pub fn font_family(mut self, family: impl Into<Prop<SharedString>>) -> Self {
        self.font_family = Some(family.into());
        self
    }

    /// `FontStyle`.
    pub fn font_style(mut self, style: FontStyle) -> Self {
        self.font_style = style;
        self
    }

    /// `FontStyle="Italic"`.
    pub fn italic(self) -> Self {
        self.font_style(FontStyle::Italic)
    }

    /// `CharacterSpacing`, in 1/1000 em.
    pub fn character_spacing(mut self, character_spacing: impl Into<Prop<f64>>) -> Self {
        self.character_spacing = character_spacing.into();
        self
    }

    /// `Foreground`, overriding the theme's primary text colour.
    pub fn foreground(mut self, foreground: impl Into<Prop<AdaptiveColor>>) -> Self {
        self.foreground = Some(foreground.into());
        self
    }

    /// The field's minimum width.
    pub fn min_width(mut self, min_width: impl Into<Prop<f32>>) -> Self {
        self.min_width = min_width.into();
        self
    }

    /// An explicit accessible name, for a field labelled by an adjacent text
    /// block rather than by a `Header`.
    pub fn accessibility_label(mut self, label: impl Into<Prop<SharedString>>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }
}

/// A WinUI `TextBox` whose text is held by the caller.
///
/// `header` is the label above the field (`None` or an empty string hides it).
/// `text` is the live text; `change` receives each user edit and the caller
/// writes accepted text back to that signal. Programmatic signal writes update
/// the editor without invoking `change`.
///
/// While the field is focused and holds text — and unless it is disabled or
/// read-only — the template's DeleteButton appears at the right edge and
/// clears it. Multi-line fields grow with their content instead of scrolling.
pub fn fluent_text_box(
    header: impl Into<Prop<Option<SharedString>>>,
    text: Signal<String>,
    settings: TextBoxSettings,
    change: impl Fn(SharedString) + 'static,
) -> View {
    let theme = FluentTheme::current();
    let p = theme.palette;
    let header = header.into();
    let change = stored(Rc::new(change) as Rc<dyn Fn(SharedString)>);

    let focused = signal(false);
    // WinUI's `ButtonVisible` state covers "pointer over" as well as focus.
    let hovered = signal(false);
    // The caller's signal is authoritative, but a proposed edit must be drawn
    // before the answer arrives. If the caller rejects it, clearing the draft
    // after this frame redraws the signal's old value.
    let draft = signal(None::<String>);
    let anchor = element_ref();

    let shown = move || draft.get().unwrap_or_else(|| text.get());
    let clear_visible = move || {
        clear_available(
            focused.get() || hovered.get(),
            settings.readonly.get(),
            settings.disabled.get(),
            &shown(),
        )
    };
    let right_inset = move || {
        if clear_visible() {
            CLEAR_INSET
        } else {
            TEXT_INSET
        }
    };

    let field_text = FieldText {
        size: settings.font_size,
        family: settings.font_family,
        italic: settings.font_style == FontStyle::Italic,
        character_spacing: settings.character_spacing,
        foreground: settings.foreground,
        selection: settings.selection_color,
    };

    let primary = input()
        .element_ref(&anchor)
        .w_full()
        .pl(px(10.0))
        .pr(move || px(right_inset()))
        .border(px(0.0))
        .bg(AdaptiveColor::TRANSPARENT)
        .value(shown)
        .placeholder(move || settings.placeholder.get().to_string())
        .multiline(settings.multiline)
        .max_length(move || effective_max_length(settings.max_length.get()))
        .readonly(move || settings.readonly.get())
        .auto_correct(move || settings.spell_check.get())
        .label(move || match settings.accessibility_label {
            Some(label) => label.get(),
            None => accessible_label(header.get().as_deref(), &settings.placeholder.get()),
        })
        .focusable(move || !settings.disabled.get())
        .disabled(move || settings.disabled.get())
        .on_change(move |next: &str| {
            if settings.disabled.get_untracked()
                || settings.readonly.get_untracked()
                || next == shown()
            {
                return;
            }
            let next = next.to_owned();
            draft.set(Some(next.clone()));
            (change.get())(next.into());
            after_render(move || {
                draft.try_set(None);
            });
        })
        .on_focus(move || {
            if settings.disabled.get_untracked() {
                anchor.blur();
                return;
            }
            focused.set(true);
        })
        .on_blur(move || focused.set(false));
    let clear = when(clear_visible, move || {
        button(
            p,
            fluent_glyph("dismiss"),
            "Clear text".into(),
            settings.disabled,
            Rc::new(move || {
                draft.set(Some(String::new()));
                (change.get())(SharedString::default());
                after_render(move || {
                    draft.try_set(None);
                });
                anchor.focus();
            }),
            CLEAR_MARGIN,
            CLEAR_WIDTH,
            if settings.multiline {
                HelperButton::ClearStretch
            } else {
                HelperButton::Clear
            },
        )
    });

    let field = text_field(
        p,
        primary,
        shown,
        focused,
        hovered,
        settings.disabled,
        right_inset,
        || false,
        None,
        field_text,
        settings.multiline,
    )
    .child(clear);
    let header_element = when(
        move || header.get().is_some_and(|text| !text.is_empty()),
        move || {
            text_label(move || header.get().unwrap_or_default())
                .text_size(px(DEFAULT_FONT_SIZE))
                .line_height(px(20.0))
                .text_color(move || {
                    if settings.disabled.get() {
                        p.disabled_text
                    } else {
                        p.ink
                    }
                })
        },
    );

    view()
        .flex_col()
        .w_full()
        .min_w(move || px(settings.min_width.get()))
        .gap(px(HEADER_GAP))
        .child(header_element)
        .child(field)
}

/// The field's accessible name: the header when it has one, else the
/// placeholder, matching WinUI's header/placeholder automation name.
fn accessible_label(header: Option<&str>, placeholder: &str) -> SharedString {
    match header {
        Some(header) if !header.is_empty() => header.to_owned().into(),
        _ => placeholder.to_owned().into(),
    }
}

/// WinUI's zero `MaxLength` means unset; NSH spells that `u32::MAX`.
fn effective_max_length(limit: u32) -> u32 {
    if limit == 0 { u32::MAX } else { limit }
}

/// The template's `ButtonVisible` state: a focused, non-empty, editable
/// field shows the DeleteButton. A read-only field still shows it, as in
/// WinUI, because clearing is a programmatic edit rather than typing.
fn clear_available(focused: bool, readonly: bool, disabled: bool, text: &str) -> bool {
    focused && !readonly && !disabled && !text.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clear_button_follows_focus_text_and_state() {
        assert!(clear_available(true, false, false, "abc"));
        assert!(!clear_available(false, false, false, "abc"));
        assert!(!clear_available(true, false, false, ""));
        assert!(!clear_available(true, false, true, "abc"));
        assert!(!clear_available(true, true, false, "abc"));
    }

    #[test]
    fn zero_max_length_means_unlimited() {
        assert_eq!(effective_max_length(0), u32::MAX);
        assert_eq!(effective_max_length(12), 12);
    }

    #[test]
    fn defaults_match_the_winui_text_box() {
        let runtime = nsh_core::element::Runtime::default();
        let _entered = runtime.enter();
        let settings = TextBoxSettings::new();
        assert_eq!(settings.font_size.get_untracked(), DEFAULT_FONT_SIZE);
        assert_eq!(settings.max_length.get_untracked(), 0);
        assert!(settings.spell_check.get_untracked());
        assert_eq!(settings.min_width.get_untracked(), MIN_WIDTH);
        assert!(!settings.multiline);
        assert!(settings.font_family.is_none());
        assert!(settings.selection_color.is_none());
        assert!(settings.foreground.is_none());
        assert_eq!(settings.font_style, FontStyle::Normal);
    }

    #[test]
    fn builders_store_their_properties() {
        let runtime = nsh_core::element::Runtime::default();
        let _entered = runtime.enter();
        let settings = TextBoxSettings::new()
            .multiline(true)
            .font_style(FontStyle::Italic)
            .font_family("Arial")
            .character_spacing(200.0);
        assert!(settings.multiline);
        assert_eq!(settings.font_style, FontStyle::Italic);
        assert!(settings.font_family.is_some());
        assert_eq!(settings.character_spacing.get_untracked(), 200.0);
    }

    #[test]
    fn single_line_height_follows_the_font_size() {
        use super::super::text_field::single_line_height;
        // WinUI's 32 DIP floor at the 14 DIP default.
        assert_eq!(single_line_height(14.0), 32.0);
        // A 24 DIP line: 4/3 of the size plus the 11 DIP padding and borders.
        assert_eq!(single_line_height(24.0), 45.0);
        // Degenerate sizes fall back to the default and its floor.
        assert_eq!(single_line_height(f32::NAN), 32.0);
        assert_eq!(single_line_height(0.0), 32.0);
    }
}
