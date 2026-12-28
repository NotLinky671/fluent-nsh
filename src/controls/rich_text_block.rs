//! WinUI's `RichTextBlock`: read-only, multi-paragraph text with inline
//! formatting, hyperlinks and inline UI elements.
//!
//! The whole block is laid out by one NSH text node. Paragraphs are separated
//! by hard line breaks inside that node, so wrapping, `MaxLines`, trimming and
//! selection work across the block rather than per paragraph. Paragraph
//! formatting maps to text styles; per-paragraph alignment and margins are not
//! available in NSH 0.11.1 (see `docs/controls/rich-text-block.md`).

use std::rc::Rc;

use nsh_core::LineHeight;
use nsh_core::prelude::*;

use super::text_block::{
    FontStyle, TextAlignment, TextTrimming, TextWrapping, effective_line_count, ellipsize_mode,
    explicit_line_height, has_explicit_line_break, letter_spacing_dips,
};
use crate::math::element as math_element;
use crate::math::{MathExpression, sanitized_size};
use crate::theme::FluentTheme;

/// WinUI `TextDecorations`: a set of lines drawn on text.
///
/// One value can carry both [`TextDecorations::UNDERLINE`] and
/// [`TextDecorations::STRIKETHROUGH`]. [`TextDecorations::NONE`] explicitly
/// clears lines inherited from an enclosing span.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TextDecorations(u8);

impl TextDecorations {
    /// No decorations; clears inherited ones in a [`RichTextStyle`].
    pub const NONE: Self = Self(0);
    /// A line under the text.
    pub const UNDERLINE: Self = Self(1);
    /// A line through the text.
    pub const STRIKETHROUGH: Self = Self(2);

    /// Only an underline. Equivalent to [`TextDecorations::UNDERLINE`].
    pub const fn underline() -> Self {
        Self::UNDERLINE
    }

    /// Only a strikethrough. Equivalent to [`TextDecorations::STRIKETHROUGH`].
    pub const fn strikethrough() -> Self {
        Self::STRIKETHROUGH
    }

    /// Whether every line in `other` is also in `self`.
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    /// Whether no line is set.
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Combine two decoration sets.
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

impl std::ops::BitOr for TextDecorations {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        self.union(rhs)
    }
}

/// Formatting shared by runs, spans, paragraphs and hyperlinks.
///
/// Every field is optional: `None` inherits from the enclosing element and,
/// at the top, from [`RichTextBlockSettings`]. Inline formatting is static
/// (set when the element is built); rebuild the block to change it. Block-level
/// reactive properties still flow into every unconditional span.
#[derive(Clone, Debug, Default)]
pub struct RichTextStyle {
    /// `FontFamily`.
    pub font_family: Option<SharedString>,
    /// `FontSize` in DIPs.
    pub font_size: Option<f32>,
    /// `FontWeight`.
    pub font_weight: Option<FontWeight>,
    /// `FontStyle`.
    pub font_style: Option<FontStyle>,
    /// `Foreground`. A static adaptive colour on an inline span; block-level
    /// foreground remains reactive through [`RichTextBlockSettings::foreground`].
    pub foreground: Option<AdaptiveColor>,
    /// `CharacterSpacing` in 1/1000 em.
    pub character_spacing: Option<f64>,
    /// `LineHeight` in DIPs; `0` or a negative value means the natural height.
    pub line_height: Option<f64>,
    /// `TextDecorations`; `None` inherits.
    pub decorations: Option<TextDecorations>,
}

impl RichTextStyle {
    /// An empty style that inherits everything.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the font family.
    pub fn font_family(mut self, family: impl Into<SharedString>) -> Self {
        self.font_family = Some(family.into());
        self
    }

    /// Set the font size in DIPs.
    pub fn font_size(mut self, size: f32) -> Self {
        self.font_size = Some(size);
        self
    }

    /// Set the font weight.
    pub fn font_weight(mut self, weight: FontWeight) -> Self {
        self.font_weight = Some(weight);
        self
    }

    /// Set `FontWeight="Bold"`.
    pub fn bold(self) -> Self {
        self.font_weight(FontWeight::BOLD)
    }

    /// Set `FontWeight="SemiBold"`.
    pub fn semibold(self) -> Self {
        self.font_weight(FontWeight::SEMIBOLD)
    }

    /// Set the font style.
    pub fn font_style(mut self, style: FontStyle) -> Self {
        self.font_style = Some(style);
        self
    }

    /// Set `FontStyle="Italic"`.
    pub fn italic(self) -> Self {
        self.font_style(FontStyle::Italic)
    }

    /// Set the foreground.
    pub fn foreground(mut self, color: AdaptiveColor) -> Self {
        self.foreground = Some(color);
        self
    }

    /// Set character spacing in 1/1000 em.
    pub fn character_spacing(mut self, spacing: f64) -> Self {
        self.character_spacing = Some(spacing);
        self
    }

    /// Set line height in DIPs; `0` restores the natural height.
    pub fn line_height(mut self, height: f64) -> Self {
        self.line_height = Some(height);
        self
    }

    /// Replace the decorations with `decorations`.
    pub fn decorations(mut self, decorations: TextDecorations) -> Self {
        self.decorations = Some(decorations);
        self
    }

    /// Set exactly an underline (clears an inherited strikethrough).
    pub fn underline(self) -> Self {
        self.decorations(TextDecorations::UNDERLINE)
    }

    /// Set exactly a strikethrough (clears an inherited underline).
    pub fn strikethrough(self) -> Self {
        self.decorations(TextDecorations::STRIKETHROUGH)
    }
}

/// A run of text with one style.
#[derive(Clone, Debug)]
pub struct RichRun {
    /// The visible characters. Newlines inside a run break the line.
    pub text: SharedString,
    /// Formatting applied to the run.
    pub style: RichTextStyle,
}

impl RichRun {
    /// A run with no overrides.
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            style: RichTextStyle::default(),
        }
    }

    /// Replace the run's style.
    pub fn style(mut self, style: RichTextStyle) -> Self {
        self.style = style;
        self
    }

    /// Set the font family.
    pub fn font_family(self, family: impl Into<SharedString>) -> Self {
        self.map_style(|style| style.font_family(family))
    }

    /// Set the font size in DIPs.
    pub fn font_size(self, size: f32) -> Self {
        self.map_style(|style| style.font_size(size))
    }

    /// Set the font weight.
    pub fn font_weight(self, weight: FontWeight) -> Self {
        self.map_style(|style| style.font_weight(weight))
    }

    /// Set `FontWeight="Bold"`.
    pub fn bold(self) -> Self {
        self.map_style(RichTextStyle::bold)
    }

    /// Set `FontWeight="SemiBold"`.
    pub fn semibold(self) -> Self {
        self.map_style(RichTextStyle::semibold)
    }

    /// Set `FontStyle="Italic"`.
    pub fn italic(self) -> Self {
        self.map_style(RichTextStyle::italic)
    }

    /// Set the foreground.
    pub fn foreground(self, color: AdaptiveColor) -> Self {
        self.map_style(|style| style.foreground(color))
    }

    /// Set character spacing in 1/1000 em.
    pub fn character_spacing(self, spacing: f64) -> Self {
        self.map_style(|style| style.character_spacing(spacing))
    }

    /// Set line height in DIPs; `0` restores the natural height.
    pub fn line_height(self, height: f64) -> Self {
        self.map_style(|style| style.line_height(height))
    }

    /// Replace the decorations.
    pub fn decorations(self, decorations: TextDecorations) -> Self {
        self.map_style(|style| style.decorations(decorations))
    }

    /// Underline the run.
    pub fn underline(self) -> Self {
        self.map_style(RichTextStyle::underline)
    }

    /// Strike the run through.
    pub fn strikethrough(self) -> Self {
        self.map_style(RichTextStyle::strikethrough)
    }

    fn map_style(mut self, f: impl FnOnce(RichTextStyle) -> RichTextStyle) -> Self {
        self.style = f(self.style);
        self
    }
}

impl From<&'static str> for RichRun {
    fn from(text: &'static str) -> Self {
        Self::new(text)
    }
}

impl From<String> for RichRun {
    fn from(text: String) -> Self {
        Self::new(text)
    }
}

impl From<SharedString> for RichRun {
    fn from(text: SharedString) -> Self {
        Self::new(text)
    }
}

/// A styled inline container: WinUI `Span`.
#[derive(Default)]
pub struct RichSpan {
    /// Nested inline content.
    pub inlines: Vec<RichInline>,
    /// Formatting inherited by the nested content unless it overrides it.
    pub style: RichTextStyle,
}

impl RichSpan {
    /// An empty span with no overrides.
    pub fn new() -> Self {
        Self::default()
    }

    /// Append inline content, such as a string, [`RichRun`], another span or
    /// an inline UI element.
    pub fn child(mut self, inline: impl Into<RichInline>) -> Self {
        self.inlines.push(inline.into());
        self
    }

    /// Replace the span's style.
    pub fn style(mut self, style: RichTextStyle) -> Self {
        self.style = style;
        self
    }

    /// Set the font family.
    pub fn font_family(self, family: impl Into<SharedString>) -> Self {
        self.map_style(|style| style.font_family(family))
    }

    /// Set the font size in DIPs.
    pub fn font_size(self, size: f32) -> Self {
        self.map_style(|style| style.font_size(size))
    }

    /// Set the font weight.
    pub fn font_weight(self, weight: FontWeight) -> Self {
        self.map_style(|style| style.font_weight(weight))
    }

    /// Set `FontWeight="Bold"`.
    pub fn bold(mut self) -> Self {
        self.style = self.style.bold();
        self
    }

    /// Set `FontWeight="SemiBold"`.
    pub fn semibold(mut self) -> Self {
        self.style = self.style.semibold();
        self
    }

    /// Set `FontStyle="Italic"`.
    pub fn italic(mut self) -> Self {
        self.style = self.style.italic();
        self
    }

    /// Set the foreground.
    pub fn foreground(mut self, color: AdaptiveColor) -> Self {
        self.style = self.style.foreground(color);
        self
    }

    /// Set character spacing in 1/1000 em.
    pub fn character_spacing(mut self, spacing: f64) -> Self {
        self.style = self.style.character_spacing(spacing);
        self
    }

    /// Set line height in DIPs; `0` restores the natural height.
    pub fn line_height(mut self, height: f64) -> Self {
        self.style = self.style.line_height(height);
        self
    }

    /// Replace the decorations.
    pub fn decorations(mut self, decorations: TextDecorations) -> Self {
        self.style = self.style.decorations(decorations);
        self
    }

    /// Underline the span.
    pub fn underline(mut self) -> Self {
        self.style = self.style.underline();
        self
    }

    /// Strike the span through.
    pub fn strikethrough(mut self) -> Self {
        self.style = self.style.strikethrough();
        self
    }

    fn map_style(mut self, f: impl FnOnce(RichTextStyle) -> RichTextStyle) -> Self {
        self.style = f(self.style);
        self
    }
}

/// An inline hyperlink: WinUI `Hyperlink`.
///
/// It opens `uri` with the platform's default handler when NSH activates the
/// link. `on_click` runs first. With only `on_click` and no `uri`, it is an
/// activation without navigation. Inline links are ranges in the block's single
/// text node rather than separate keyboard focus stops; Tab/Enter/Space
/// navigation is not implemented. The default look is the theme's hyperlink
/// colours with an underline; set [`Self::foreground`] or
/// [`Self::decorations`] to override it.
pub struct RichHyperlink {
    /// `NavigateUri`; `None` creates a callback-only link.
    pub uri: Option<SharedString>,
    /// Runs after a successful press, before the URI is opened.
    pub on_click: Option<Rc<dyn Fn()>>,
    /// Link text and inline content. Links cannot nest.
    pub inlines: Vec<RichInline>,
    /// Formatting overrides; `None` uses the link's accent colours and
    /// underline.
    pub style: RichTextStyle,
}

impl RichHyperlink {
    /// A link to `uri`.
    pub fn new(uri: impl Into<SharedString>) -> Self {
        Self {
            uri: Some(uri.into()),
            on_click: None,
            inlines: Vec::new(),
            style: RichTextStyle::default(),
        }
    }

    /// A link without a destination that only runs `on_click` when activated.
    pub fn action(on_click: impl Fn() + 'static) -> Self {
        Self {
            uri: None,
            on_click: Some(Rc::new(on_click)),
            inlines: Vec::new(),
            style: RichTextStyle::default(),
        }
    }

    /// Replace `NavigateUri`.
    pub fn uri(mut self, uri: impl Into<SharedString>) -> Self {
        self.uri = Some(uri.into());
        self
    }

    /// Set the click callback, which runs before the URI is opened.
    pub fn on_click(mut self, on_click: impl Fn() + 'static) -> Self {
        self.on_click = Some(Rc::new(on_click));
        self
    }

    /// Append inline content, such as a string, a run or a styled span.
    pub fn child(mut self, inline: impl Into<RichInline>) -> Self {
        self.inlines.push(inline.into());
        self
    }

    /// Append a plain run of link text.
    pub fn run(self, text: impl Into<SharedString>) -> Self {
        self.child(RichRun::new(text))
    }

    /// Replace the style overrides.
    pub fn style(mut self, style: RichTextStyle) -> Self {
        self.style = style;
        self
    }

    /// Set the rest foreground, overriding the accent link colour.
    pub fn foreground(mut self, color: AdaptiveColor) -> Self {
        self.style = self.style.foreground(color);
        self
    }

    /// Replace the decorations, overriding the default underline.
    pub fn decorations(mut self, decorations: TextDecorations) -> Self {
        self.style = self.style.decorations(decorations);
        self
    }

    /// Set the font size in DIPs.
    pub fn font_size(mut self, size: f32) -> Self {
        self.style = self.style.font_size(size);
        self
    }

    /// Set the font weight.
    pub fn font_weight(mut self, weight: FontWeight) -> Self {
        self.style = self.style.font_weight(weight);
        self
    }

    /// Set `FontStyle="Italic"`.
    pub fn italic(mut self) -> Self {
        self.style = self.style.italic();
        self
    }
}

/// One inline item in a [`RichParagraph`].
pub enum RichInline {
    /// Plain or styled text.
    Run(RichRun),
    /// A styled inline container.
    Span(RichSpan),
    /// `Bold`: bold text, equivalent to a bold [`RichSpan`].
    Bold(Vec<RichInline>),
    /// `Italic`: italic text, equivalent to an italic [`RichSpan`].
    Italic(Vec<RichInline>),
    /// `Underline`: underlined text, equivalent to an underlined [`RichSpan`].
    Underline(Vec<RichInline>),
    /// A hyperlink.
    Hyperlink(RichHyperlink),
    /// `LineBreak`: a hard line break.
    LineBreak,
    /// `InlineUIContainer`: an embedded element, laid out inside the text.
    InlineUi(Box<AnyElement>),
    /// A formula, typeset inline in the flow of the paragraph. See
    /// [`crate::math`] for the engine and [`RichInline::math`] for the
    /// builder.
    Math(MathExpression),
}

impl RichInline {
    /// Embed any element inside the text, like WinUI's `InlineUIContainer`.
    pub fn ui(element: impl IntoElement) -> Self {
        Self::InlineUi(Box::new(element.into_element()))
    }

    /// A formula set in the flow of the paragraph, like WinUI's math zone in
    /// a rich text block: the surrounding text wraps around it, the line grows
    /// to fit it, and the formula sits on the math axis of the line.
    pub fn math(expression: impl Into<MathExpression>) -> Self {
        Self::Math(expression.into())
    }
}

impl From<&'static str> for RichInline {
    fn from(text: &'static str) -> Self {
        Self::Run(text.into())
    }
}

impl From<String> for RichInline {
    fn from(text: String) -> Self {
        Self::Run(text.into())
    }
}

impl From<SharedString> for RichInline {
    fn from(text: SharedString) -> Self {
        Self::Run(text.into())
    }
}

impl From<RichRun> for RichInline {
    fn from(run: RichRun) -> Self {
        Self::Run(run)
    }
}

impl From<RichSpan> for RichInline {
    fn from(span: RichSpan) -> Self {
        Self::Span(span)
    }
}

impl From<MathExpression> for RichInline {
    fn from(expression: MathExpression) -> Self {
        Self::Math(expression)
    }
}

impl From<RichHyperlink> for RichInline {
    fn from(link: RichHyperlink) -> Self {
        Self::Hyperlink(link)
    }
}

/// One paragraph of a [`RichText`], like WinUI's `Paragraph`.
#[derive(Default)]
pub struct RichParagraph {
    /// Runs, spans, links, breaks and inline UI in order.
    pub inlines: Vec<RichInline>,
    /// Paragraph-wide formatting inherited by its inlines.
    pub style: RichTextStyle,
}

impl RichParagraph {
    /// An empty paragraph with no overrides.
    pub fn new() -> Self {
        Self::default()
    }

    /// A paragraph containing one plain run.
    pub fn plain(text: impl Into<SharedString>) -> Self {
        Self::new().run(text)
    }

    /// Append inline content.
    pub fn child(mut self, inline: impl Into<RichInline>) -> Self {
        self.inlines.push(inline.into());
        self
    }

    /// Append a plain run.
    pub fn run(self, text: impl Into<SharedString>) -> Self {
        self.child(RichRun::new(text))
    }

    /// Append a styled run.
    pub fn styled_run(self, run: RichRun) -> Self {
        self.child(run)
    }

    /// Append a span.
    pub fn span(self, span: RichSpan) -> Self {
        self.child(span)
    }

    /// Append a formula.
    pub fn math(self, expression: impl Into<MathExpression>) -> Self {
        self.child(RichInline::Math(expression.into()))
    }

    /// Append a bold run.
    pub fn bold(self, text: impl Into<SharedString>) -> Self {
        self.child(RichInline::Bold(vec![RichRun::new(text).into()]))
    }

    /// Append an italic run.
    pub fn italic_text(self, text: impl Into<SharedString>) -> Self {
        self.child(RichInline::Italic(vec![RichRun::new(text).into()]))
    }

    /// Append an underlined run.
    pub fn underlined(self, text: impl Into<SharedString>) -> Self {
        self.child(RichInline::Underline(vec![RichRun::new(text).into()]))
    }

    /// Append a hyperlink.
    pub fn hyperlink(self, link: RichHyperlink) -> Self {
        self.child(link)
    }

    /// Append a hard line break.
    pub fn line_break(mut self) -> Self {
        self.inlines.push(RichInline::LineBreak);
        self
    }

    /// Append an inline UI element.
    pub fn inline_ui(self, element: impl IntoElement) -> Self {
        self.child(RichInline::ui(element))
    }

    /// Replace the paragraph style.
    pub fn style(mut self, style: RichTextStyle) -> Self {
        self.style = style;
        self
    }

    /// Set the font family for the paragraph.
    pub fn font_family(mut self, family: impl Into<SharedString>) -> Self {
        self.style = self.style.font_family(family);
        self
    }

    /// Set the font size in DIPs for the paragraph.
    pub fn font_size(mut self, size: f32) -> Self {
        self.style = self.style.font_size(size);
        self
    }

    /// Set the font weight for the paragraph.
    pub fn font_weight(mut self, weight: FontWeight) -> Self {
        self.style = self.style.font_weight(weight);
        self
    }

    /// Underline the whole paragraph.
    pub fn underline(mut self) -> Self {
        self.style = self.style.underline();
        self
    }

    /// Strike the whole paragraph through.
    pub fn strikethrough(mut self) -> Self {
        self.style = self.style.strikethrough();
        self
    }

    /// Set the paragraph foreground.
    pub fn foreground(mut self, color: AdaptiveColor) -> Self {
        self.style = self.style.foreground(color);
        self
    }

    /// Set paragraph character spacing in 1/1000 em.
    pub fn character_spacing(mut self, spacing: f64) -> Self {
        self.style = self.style.character_spacing(spacing);
        self
    }

    /// Set paragraph line height in DIPs; `0` restores the natural height.
    pub fn line_height(mut self, height: f64) -> Self {
        self.style = self.style.line_height(height);
        self
    }
}

impl From<&'static str> for RichParagraph {
    fn from(text: &'static str) -> Self {
        Self::plain(text)
    }
}

impl From<String> for RichParagraph {
    fn from(text: String) -> Self {
        Self::plain(text)
    }
}

/// The content of a [`fluent_rich_text_block`]: one or more paragraphs.
///
/// A string converts to a single paragraph with one run, so existing plain
/// text can be passed directly. Use [`RichText::paragraph`] to build multiple
/// paragraphs or formatted inline content.
pub struct RichText {
    /// Paragraphs in order, each starting on a new line.
    pub paragraphs: Vec<RichParagraph>,
}

impl Default for RichText {
    fn default() -> Self {
        Self::new()
    }
}

impl RichText {
    /// An empty block.
    pub fn new() -> Self {
        Self {
            paragraphs: Vec::new(),
        }
    }

    /// Append a paragraph.
    pub fn paragraph(mut self, paragraph: impl Into<RichParagraph>) -> Self {
        self.paragraphs.push(paragraph.into());
        self
    }

    /// The plain text of every paragraph, joined by `\n`, without inline UI
    /// placeholders.
    pub fn plain_text(&self) -> String {
        let mut out = String::new();
        for (index, paragraph) in self.paragraphs.iter().enumerate() {
            if index > 0 {
                out.push('\n');
            }
            push_inline_text(&paragraph.inlines, &mut out);
        }
        out
    }
}

impl From<&'static str> for RichText {
    fn from(text: &'static str) -> Self {
        Self::new().paragraph(text)
    }
}

impl From<String> for RichText {
    fn from(text: String) -> Self {
        Self::new().paragraph(text)
    }
}

impl From<RichParagraph> for RichText {
    fn from(paragraph: RichParagraph) -> Self {
        Self::new().paragraph(paragraph)
    }
}

impl From<Vec<RichParagraph>> for RichText {
    fn from(paragraphs: Vec<RichParagraph>) -> Self {
        Self { paragraphs }
    }
}

fn push_inline_text(inlines: &[RichInline], out: &mut String) {
    for inline in inlines {
        match inline {
            RichInline::Run(run) => out.push_str(&run.text),
            RichInline::Span(span) => push_inline_text(&span.inlines, out),
            RichInline::Bold(items) | RichInline::Italic(items) | RichInline::Underline(items) => {
                push_inline_text(items, out)
            }
            RichInline::Hyperlink(link) => push_inline_text(&link.inlines, out),
            RichInline::LineBreak => out.push('\n'),
            RichInline::InlineUi(_) => {}
            RichInline::Math(expression) => out.push_str(&expression.plain_text()),
        }
    }
}

fn inline_has_line_break(inlines: &[RichInline]) -> bool {
    inlines.iter().any(|inline| match inline {
        RichInline::Run(run) => has_explicit_line_break(&run.text),
        RichInline::Span(span) => inline_has_line_break(&span.inlines),
        RichInline::Bold(items) | RichInline::Italic(items) | RichInline::Underline(items) => {
            inline_has_line_break(items)
        }
        RichInline::Hyperlink(link) => inline_has_line_break(&link.inlines),
        RichInline::LineBreak => true,
        RichInline::InlineUi(_) | RichInline::Math(_) => false,
    })
}

fn content_has_line_break(content: &RichText) -> bool {
    content.paragraphs.len() > 1
        || content
            .paragraphs
            .iter()
            .any(|paragraph| inline_has_line_break(&paragraph.inlines))
}

/// WinUI `RichTextBlock`'s properties.
///
/// The raw control defaults to 14 DIP Regular, no wrapping, no trimming, no
/// line limit, left alignment, natural line height, normal spacing and no
/// padding. Inline formatting is carried by [`RichText`], not by these block
/// properties.
#[derive(Clone, Copy, Debug)]
pub struct RichTextBlockSettings {
    /// `FontSize` in DIPs. Defaults to 14. Reactive.
    pub font_size: Prop<f32>,
    /// `FontWeight`. Defaults to Normal. Static.
    pub font_weight: FontWeight,
    /// `FontFamily`. `None` keeps the inherited font. Reactive.
    pub font_family: Option<Prop<SharedString>>,
    /// `FontStyle`. Defaults to Normal and is set explicitly. Static.
    pub font_style: FontStyle,
    /// `Foreground`. `None` uses the theme's primary text colour. Reactive.
    pub foreground: Option<Prop<AdaptiveColor>>,
    /// `TextWrapping`. Defaults to `NoWrap`. Static.
    pub wrapping: TextWrapping,
    /// `TextTrimming`. Defaults to none. Reactive.
    pub trimming: Prop<TextTrimming>,
    /// `TextAlignment`. Defaults to left. Static.
    pub alignment: TextAlignment,
    /// `TextIndent` in DIPs. NSH applies it as a leading margin before each
    /// non-empty paragraph. Defaults to 0. Reactive.
    pub text_indent: Prop<f64>,
    /// `MaxLines`; `0` shows every line. Reactive.
    pub max_lines: Prop<u32>,
    /// `LineHeight` in DIPs; `0` means natural. Reactive.
    pub line_height: Prop<f64>,
    /// `CharacterSpacing` in 1/1000 em. Reactive.
    pub character_spacing: Prop<f64>,
    /// `Padding` in DIPs. Reactive.
    pub padding: Prop<Edges<f32>>,
    /// `IsTextSelectionEnabled`. Static; `false` is set explicitly.
    pub selectable: bool,
    /// `SelectionHighlightColor`. `None` keeps the platform colour. Reactive.
    pub selection_color: Option<Prop<Hsla>>,
}

impl Default for RichTextBlockSettings {
    fn default() -> Self {
        Self {
            font_size: Prop::from(14.0_f32),
            font_weight: FontWeight::NORMAL,
            font_family: None,
            font_style: FontStyle::Normal,
            foreground: None,
            wrapping: TextWrapping::NoWrap,
            trimming: Prop::from(TextTrimming::None),
            alignment: TextAlignment::Left,
            text_indent: Prop::from(0.0_f64),
            max_lines: Prop::from(0_u32),
            line_height: Prop::from(0.0_f64),
            character_spacing: Prop::from(0.0_f64),
            padding: Prop::from(Edges::all(0.0_f32)),
            selectable: false,
            selection_color: None,
        }
    }
}

impl RichTextBlockSettings {
    /// The raw `RichTextBlock` defaults.
    pub fn new() -> Self {
        Self::default()
    }

    /// `FontSize` in DIPs. Reactive.
    pub fn font_size(mut self, size: impl Into<Prop<f32>>) -> Self {
        self.font_size = size.into();
        self
    }

    /// `FontWeight`. Static.
    pub fn font_weight(mut self, weight: FontWeight) -> Self {
        self.font_weight = weight;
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

    /// `Foreground`. Reactive.
    pub fn foreground(mut self, color: impl Into<Prop<AdaptiveColor>>) -> Self {
        self.foreground = Some(color.into());
        self
    }

    /// `TextWrapping`. Static.
    pub fn wrapping(mut self, wrapping: TextWrapping) -> Self {
        self.wrapping = wrapping;
        self
    }

    /// `TextTrimming`. Reactive.
    pub fn trimming(mut self, trimming: impl Into<Prop<TextTrimming>>) -> Self {
        self.trimming = trimming.into();
        self
    }

    /// `TextAlignment`. Static.
    pub fn alignment(mut self, alignment: TextAlignment) -> Self {
        self.alignment = alignment;
        self
    }

    /// `TextIndent` in DIPs. Reactive.
    pub fn text_indent(mut self, indent: impl Into<Prop<f64>>) -> Self {
        self.text_indent = indent.into();
        self
    }

    /// `MaxLines`; `0` shows every line. Reactive.
    pub fn max_lines(mut self, lines: impl Into<Prop<u32>>) -> Self {
        self.max_lines = lines.into();
        self
    }

    /// `LineHeight` in DIPs; `0` means natural. Reactive.
    pub fn line_height(mut self, height: impl Into<Prop<f64>>) -> Self {
        self.line_height = height.into();
        self
    }

    /// `CharacterSpacing` in 1/1000 em. Reactive.
    pub fn character_spacing(mut self, spacing: impl Into<Prop<f64>>) -> Self {
        self.character_spacing = spacing.into();
        self
    }

    /// `Padding` in DIPs. Reactive.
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

/// A WinUI `RichTextBlock`: read-only formatted text with multiple paragraphs,
/// inline runs and spans, hyperlinks and inline UI.
///
/// `content` is static model data (build the element again to change it);
/// `settings` carries the reactive block properties. All paragraphs share one
/// NSH text node, so `MaxLines` and trimming count wrapped lines and hard line
/// breaks across the whole block. Each [`RichHyperlink`] becomes a native NSH
/// text-link range in that node. Links have a `Link` role and receive NSH press
/// activation, but are not separate Tab stops or UIA Invoke targets; this
/// control does not implement keyboard navigation between inline links.
///
/// ```ignore
/// use fluent_nsh::controls::{
///     RichHyperlink, RichParagraph, RichText, RichTextBlockSettings, fluent_rich_text_block,
/// };
///
/// let content = RichText::new()
///     .paragraph(RichParagraph::new().bold("Title").run(": "))
///     .paragraph(
///         RichParagraph::new()
///             .run("Read the ")
///             .hyperlink(RichHyperlink::new("https://example.com").run("documentation"))
///             .run("."),
///     );
/// let block = fluent_rich_text_block(
///     content,
///     RichTextBlockSettings::new().wrapping(TextWrapping::Wrap).selectable(true),
/// );
/// ```
pub fn fluent_rich_text_block(
    content: impl Into<RichText>,
    settings: RichTextBlockSettings,
) -> impl Element + Styled {
    let content = content.into();
    let palette = FluentTheme::current().palette();

    let RichTextBlockSettings {
        font_size,
        font_weight,
        font_family,
        font_style,
        foreground,
        wrapping,
        trimming,
        alignment,
        text_indent,
        max_lines,
        line_height,
        character_spacing,
        padding,
        selectable,
        selection_color,
    } = settings;

    let has_break = content_has_line_break(&content);

    let mut root = text("")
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
        .text_indent(move || px(text_indent.get() as f32))
        .number_of_lines(move || effective_line_count(wrapping, max_lines.get(), has_break))
        .text_overflow(move || ellipsize_mode(trimming.get()))
        .pt(move || px(padding.get().top))
        .pr(move || px(padding.get().right))
        .pb(move || px(padding.get().bottom))
        .pl(move || px(padding.get().left));

    root = match wrapping {
        TextWrapping::NoWrap => root.whitespace_nowrap(),
        TextWrapping::Wrap | TextWrapping::WrapWholeWords => root.whitespace_normal(),
    };
    root = match alignment {
        TextAlignment::Left => root.text_left(),
        TextAlignment::Center => root.text_center(),
        TextAlignment::Right => root.text_right(),
        TextAlignment::Justify => root.text_justify(),
    };
    if let Some(family) = font_family {
        root = root.font_family(move || family.get());
    }
    root = match font_style {
        FontStyle::Italic => root.italic(),
        FontStyle::Normal => root.app_class(Some("not-italic".into())),
    };
    root = if selectable {
        root.select_text()
    } else {
        root.select_none()
    };
    if let Some(color) = selection_color {
        root = root.selection_color(color);
    }

    for (index, paragraph) in content.paragraphs.into_iter().enumerate() {
        if index > 0 {
            root = root.child(text("\n"));
        }
        root = root.child(render_paragraph(paragraph, font_size));
    }

    root
}

fn render_paragraph(paragraph: RichParagraph, inherited_size: Prop<f32>) -> Text {
    let RichParagraph { inlines, style } = paragraph;
    let (mut span, size) = styled_text("", &style, inherited_size);
    for inline in inlines {
        span = span.child(render_inline(inline, size));
    }
    span
}

fn styled_text(
    initial: impl IntoReactive<SharedString>,
    style: &RichTextStyle,
    inherited_size: Prop<f32>,
) -> (Text, Prop<f32>) {
    let mut text = text(initial);
    let size = match style.font_size {
        Some(size) => {
            text = text.text_size(px(size));
            Prop::from(size)
        }
        None => inherited_size,
    };
    if let Some(family) = style.font_family.clone() {
        text = text.font_family(family);
    }
    if let Some(weight) = style.font_weight {
        text = text.font_weight(weight);
    }
    match style.font_style {
        Some(FontStyle::Italic) => {
            text = text.italic();
        }
        Some(FontStyle::Normal) => {
            text = text.app_class(Some("not-italic".into()));
        }
        None => {}
    }
    if let Some(color) = style.foreground {
        text = text.text_color(color);
    }
    if let Some(spacing) = style.character_spacing {
        let size_for_spacing = size;
        text = text.letter_spacing(move || {
            AbsoluteLength::Points(px(letter_spacing_dips(spacing, size_for_spacing.get())))
        });
    }
    if let Some(height) = style.line_height {
        text = text.line_height(move || {
            let height = explicit_line_height(height);
            if height > 0.0 {
                LineHeight::Points(px(height))
            } else {
                LineHeight::Normal
            }
        });
    }
    if let Some(decorations) = style.decorations {
        // Decoration declarations accumulate, so clear first and then add the
        // requested lines: an inner explicit value replaces the outer one.
        text = text.no_underline();
        if decorations.contains(TextDecorations::UNDERLINE) {
            text = text.underline();
        }
        if decorations.contains(TextDecorations::STRIKETHROUGH) {
            text = text.line_through();
        }
    }
    (text, size)
}

fn render_inline(inline: RichInline, inherited_size: Prop<f32>) -> AnyElement {
    match inline {
        RichInline::Run(run) => {
            let RichRun { text: value, style } = run;
            styled_text(value, &style, inherited_size).0.into_element()
        }
        RichInline::Span(span) => {
            let RichSpan { inlines, style } = span;
            let (mut text, size) = styled_text("", &style, inherited_size);
            for inline in inlines {
                text = text.child(render_inline(inline, size));
            }
            text.into_element()
        }
        RichInline::Bold(inlines) => {
            render_semantic_span(inlines, inherited_size, |style| style.bold())
        }
        RichInline::Italic(inlines) => {
            render_semantic_span(inlines, inherited_size, |style| style.italic())
        }
        RichInline::Underline(inlines) => {
            render_semantic_span(inlines, inherited_size, |style| style.underline())
        }
        RichInline::Hyperlink(link) => render_hyperlink(link, inherited_size),
        RichInline::LineBreak => text("\n").into_element(),
        RichInline::InlineUi(element) => *element,
        RichInline::Math(expression) => dynamic(move || {
            math_element::formula(&expression, sanitized_size(inherited_size.get()), None)
        }),
    }
}

fn render_semantic_span(
    inlines: Vec<RichInline>,
    inherited_size: Prop<f32>,
    style: impl FnOnce(RichTextStyle) -> RichTextStyle,
) -> AnyElement {
    let style = style(RichTextStyle::default());
    let (mut text, size) = styled_text("", &style, inherited_size);
    for inline in inlines {
        text = text.child(render_inline(inline, size));
    }
    text.into_element()
}

fn render_hyperlink(link: RichHyperlink, inherited_size: Prop<f32>) -> AnyElement {
    let theme = FluentTheme::current();
    let [rest, hover, pressed, _inactive] = theme.hyperlink_foregrounds();
    let RichHyperlink {
        uri,
        on_click,
        inlines,
        style,
    } = link;

    let explicit_decorations = style.decorations.is_some();
    let rest_color = style.foreground.unwrap_or(rest);
    let (mut text, size) = styled_text("", &style, inherited_size);
    text = text
        .cursor(Cursor::Pointer)
        .role(AccessibilityRole::Link)
        .text_color(rest_color)
        .hover(move |style| style.text_color(hover))
        .active(move |style| style.text_color(pressed));
    if !explicit_decorations {
        text = text.underline();
    }

    if let Some(uri) = uri {
        text = text.__link_href(Some(uri.clone()));
        text = text.on_press(move || {
            if let Some(click) = &on_click {
                click();
            }
            drop(open_url(uri.to_string()));
        });
    } else if let Some(click) = on_click {
        text = text.on_press(move || {
            click();
        });
    }

    for inline in inlines {
        text = text.child(render_inline(inline, size));
    }
    text.into_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_defaults_match_the_text_block_raw_controls() {
        let runtime = nsh_core::element::reactive::Runtime::default();
        let _entered = runtime.enter();

        let settings = RichTextBlockSettings::new();
        assert_eq!(settings.font_weight, FontWeight::NORMAL);
        assert_eq!(settings.font_style, FontStyle::Normal);
        assert_eq!(settings.wrapping, TextWrapping::NoWrap);
        assert_eq!(settings.alignment, TextAlignment::Left);
        assert!(!settings.selectable);
        assert!(settings.font_family.is_none());
        assert!(settings.foreground.is_none());
        assert!(settings.selection_color.is_none());
    }

    #[test]
    fn settings_builders_set_every_property() {
        let runtime = nsh_core::element::reactive::Runtime::default();
        let _entered = runtime.enter();

        let settings = RichTextBlockSettings::new()
            .font_size(18.0)
            .font_weight(FontWeight::BOLD)
            .font_family("Consolas")
            .italic()
            .foreground(AdaptiveColor::TRANSPARENT)
            .wrapping(TextWrapping::Wrap)
            .trimming(TextTrimming::CharacterEllipsis)
            .alignment(TextAlignment::Center)
            .text_indent(24.0)
            .max_lines(3)
            .line_height(22.0)
            .character_spacing(50.0)
            .padding_all(4.0)
            .selectable(true)
            .selection_color(Hsla {
                h: 0.0,
                s: 0.0,
                l: 0.0,
                a: 1.0,
            });
        assert!(settings.font_family.is_some());
        assert_eq!(settings.font_style, FontStyle::Italic);
        assert_eq!(settings.wrapping, TextWrapping::Wrap);
        assert_eq!(settings.alignment, TextAlignment::Center);
        assert!(settings.selectable);
        assert!(settings.selection_color.is_some());
    }

    #[test]
    fn decorations_compose_and_detect_members() {
        assert!(TextDecorations::NONE.is_empty());
        let both = TextDecorations::UNDERLINE | TextDecorations::STRIKETHROUGH;
        assert!(both.contains(TextDecorations::UNDERLINE));
        assert!(both.contains(TextDecorations::STRIKETHROUGH));
        assert!(!TextDecorations::UNDERLINE.contains(TextDecorations::STRIKETHROUGH));
        assert_eq!(TextDecorations::underline(), TextDecorations::UNDERLINE);
        assert_eq!(
            TextDecorations::strikethrough(),
            TextDecorations::STRIKETHROUGH
        );
    }

    #[test]
    fn plain_text_projects_paragraphs_nested_spans_links_and_breaks() {
        let content = RichText::new()
            .paragraph(
                RichParagraph::new()
                    .run("Hello ")
                    .bold("bold")
                    .run(" and ")
                    .hyperlinked_for_test("link")
                    .line_break()
                    .span(RichSpan::new().italic().child("nested")),
            )
            .paragraph(
                RichParagraph::new()
                    .underlined("underline")
                    .inline_ui(view()),
            );
        assert_eq!(
            content.plain_text(),
            "Hello bold and link\nnested\nunderline"
        );
    }

    #[test]
    fn a_string_is_one_paragraph_and_multiple_paragraphs_break_lines() {
        let one = RichText::from("a\nb");
        assert_eq!(one.paragraphs.len(), 1);
        assert_eq!(one.plain_text(), "a\nb");
        assert!(!content_has_line_break(&RichText::from("single line")));
        assert!(content_has_line_break(&one));
        let two = RichText::new().paragraph("one").paragraph("two");
        assert_eq!(two.plain_text(), "one\ntwo");
        assert!(content_has_line_break(&two));
        let empty = RichText::new().paragraph("");
        assert!(!content_has_line_break(&empty));
    }

    #[test]
    fn a_formula_projects_its_source_into_the_plain_text() {
        let content = RichText::new()
            .paragraph(
                RichParagraph::new()
                    .run("根据质能方程 ")
                    .math("E = mc^2")
                    .run(" 可以得到质量与能量的关系。"),
            )
            .paragraph(RichParagraph::new().math(r"\frac{a}{b}"));
        assert_eq!(
            content.plain_text(),
            "根据质能方程 $E = mc^2$ 可以得到质量与能量的关系。\n$\\frac{a}{b}$"
        );
    }

    #[test]
    fn a_formula_never_counts_as_an_explicit_line_break() {
        let content = RichText::new().paragraph(RichParagraph::new().math("x^2"));
        assert!(!content_has_line_break(&content));
        assert!(!inline_has_line_break(&content.paragraphs[0].inlines));
    }

    #[test]
    fn a_paragraph_mixes_runs_formulas_and_other_inline_ui() {
        let runtime = nsh_core::element::reactive::Runtime::default();
        let _entered = runtime.enter();

        let content = RichText::new().paragraph(
            RichParagraph::new()
                .run("before ")
                .bold("bold ")
                .math("x_1")
                .run(" middle ")
                .math(r"\sqrt{x}")
                .inline_ui(view().w(px(4.0)))
                .run(" after"),
        );
        let paragraph = &content.paragraphs[0];
        assert_eq!(paragraph.inlines.len(), 7);
        assert_eq!(
            paragraph
                .inlines
                .iter()
                .filter(|inline| matches!(inline, RichInline::Math(_)))
                .count(),
            2
        );
        let _element = fluent_rich_text_block(
            content,
            RichTextBlockSettings::new()
                .font_size(18.0)
                .wrapping(TextWrapping::Wrap),
        );
    }

    #[test]
    fn explicit_line_breaks_are_detected_inside_runs_and_line_breaks() {
        let run_break = RichText::new().paragraph(RichParagraph::new().run("a\r\nb"));
        assert!(content_has_line_break(&run_break));
        let semantic = RichText::new().paragraph(
            RichParagraph::new().child(RichInline::Bold(vec!["a".into(), RichInline::LineBreak])),
        );
        assert!(content_has_line_break(&semantic));
        let span_break = RichText::new().paragraph(
            RichParagraph::new().child(RichSpan::new().child(RichRun::new("a\u{2029}b"))),
        );
        assert!(content_has_line_break(&span_break));
    }

    impl RichParagraph {
        fn hyperlinked_for_test(self, label: &'static str) -> Self {
            self.hyperlink(RichHyperlink::new("https://example.com").run(label))
        }
    }
}
