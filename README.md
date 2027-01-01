# Fluent on Native Shell

**English** | [简体中文](README.zh-CN.md)

**Fluent NSH** is a Rust native desktop component library inspired by Microsoft Fluent 2 / WinUI 3, built on the published Native Shell (`nsh-*` `0.12.0`) crates.

- **Design baseline**: Colors, typography, spacing, motion, and control defaults follow WinUI templates. See the [WinUI style guide](docs/winui-style-guide.md) and the [Fluent token snapshot](design/fluent-tokens.json).
- **Platforms & current status**:
  - **Windows**: Verified on a native desktop for interaction, UI Automation accessibility, and pixel probes. Window content defaults to Segoe UI (WinUI's `XamlAutoFontFamily`).
  - **macOS**: Cross-checked on Apple Silicon with ongoing native desktop verification and visual refinement. Defaults to the system UI font.
  - Any element can override its font family via `font_family`. For the previous GPUI implementation and baselines, see the [migration archive](docs/migration-from-gpui.md).

## Workspace Layout

| Crate / Path | Description |
| --- | --- |
| [`fluent-nsh`](Cargo.toml) | Core library exporting theming, windowing, navigation, icons, and Fluent controls |
| [`fluent-nsh-showcase`](showcase/Cargo.toml) | Standalone single-control specimens (no sidebar or chrome) for case-by-case WinUI comparison |

## Quick Start

The pinned Rust toolchain (`1.98.0`, MSRV `1.97`) is configured in [`rust-toolchain.toml`](rust-toolchain.toml). Run from the repository root on Windows or macOS:

### Run Standalone Control Specimens (Showcase)

```sh
cargo run -p fluent-nsh-showcase --bin button --locked
cargo run -p fluent-nsh-showcase --bin auto_suggest_box --locked
cargo run -p fluent-nsh-showcase --bin slider --locked
cargo run -p fluent-nsh-showcase --bin number_box --locked
```

All specimens accept theme-pinning flags for visual review and screenshots:

- `--light` / `--dark`
- `--high-contrast-preview`
- `--reduced-motion`

See the component table below for all available `--bin` targets.

## Controls & Public APIs

### Input & Selection Controls

| Control | Primary APIs | Spec | Showcase `--bin` |
| --- | --- | --- | --- |
| Button | `fluent_button`, `fluent_icon_button`, `fluent_button_with` | [button.md](docs/controls/button.md) | `button` |
| DropDownButton | `fluent_drop_down_button`, `fluent_drop_down_icon_button` | [drop-down-button.md](docs/controls/drop-down-button.md) | `drop_down_button` |
| HyperlinkButton | `fluent_hyperlink`, `fluent_hyperlink_with` | [hyperlink-button.md](docs/controls/hyperlink-button.md) | `hyperlink_button` |
| RepeatButton | `fluent_repeat_button` | [repeat-button.md](docs/controls/repeat-button.md) | `repeat_button` |
| ToggleButton | `fluent_toggle_button`, `fluent_toggle_icon_button`, `fluent_toggle_button_with` | [toggle-button.md](docs/controls/toggle-button.md) | `toggle_button` |
| SplitButton | `fluent_split_button` | [split-button.md](docs/controls/split-button.md) | `split_button` |
| ToggleSplitButton | `fluent_toggle_split_button` | [split-button.md](docs/controls/split-button.md) | `toggle_split_button` |
| CheckBox | `fluent_checkbox` | [checkbox.md](docs/controls/checkbox.md) | `checkbox` |
| RadioButton | `fluent_radio`, `fluent_radio_buttons`, `fluent_radio_buttons_row` | [radio-button.md](docs/controls/radio-button.md) | `radio_button` |
| CalendarView | `fluent_calendar_view`, `CalendarViewSettings`, `CalendarDate`, `CalendarSelectionMode`, `CalendarIdentifier`, `CalendarLanguage`, [`globalization::Calendar`](src/globalization/mod.rs) | [calendar-view.md](docs/controls/calendar-view.md) | `calendar_view` |
| CalendarDatePicker | `fluent_calendar_date_picker`, `fluent_calendar_date_picker_with_open`, `CalendarDatePickerSettings` | [calendar-date-picker.md](docs/controls/calendar-date-picker.md) | `calendar_date_picker` |
| DatePicker | `fluent_date_picker`, `fluent_date_picker_with_open`, `DatePickerSettings` | [date-picker.md](docs/controls/date-picker.md) | `date_picker` |
| TimePicker | `fluent_time_picker`, `fluent_time_picker_with_open`, `TimePickerSettings`, `TimeOfDay` | [time-picker.md](docs/controls/time-picker.md) | `time_picker` |
| Flyout | `fluent_flyout`, `fluent_flyout_with_open`, `FlyoutSettings`, `FlyoutPlacementMode`, `FlyoutHandle` | [flyout.md](docs/controls/flyout.md) | `flyout` |
| RatingControl | `fluent_rating_control`, `RatingControlSettings` | [rating-control.md](docs/controls/rating-control.md) | `rating_control` |
| ToggleSwitch | `fluent_toggle_switch`, `fluent_toggle_switch_with_content` | [toggle-switch.md](docs/controls/toggle-switch.md) | `toggle_switch` |
| Slider | `fluent_slider` | [slider.md](docs/controls/slider.md) | `slider` |
| Canvas | `fluent_canvas`, `CanvasSettings`, `CanvasBuilder` | [canvas.md](docs/controls/canvas.md) | `canvas` |
| Grid | `fluent_grid`, `GridSettings`, `GridBuilder`, `GridLength` | [grid.md](docs/controls/grid.md) | `grid` |
| Viewbox | `fluent_viewbox`, `fluent_viewbox_empty`, `ViewboxSettings`, `Stretch`, `StretchDirection` | [viewbox.md](docs/controls/viewbox.md) | `viewbox` |
| StackPanel | `fluent_stack_panel`, `StackPanelSettings`, `StackPanelBuilder`, `StackPanelOrientation` | [stack-panel.md](docs/controls/stack-panel.md) | `stack_panel` |
| VariableSizedWrapGrid | `fluent_variable_sized_wrap_grid`, `VariableSizedWrapGridSettings`, `VariableSizedWrapGridBuilder`, `VariableSizedWrapGridOrientation`, `HorizontalChildrenAlignment`, `VerticalChildrenAlignment` | [variable-sized-wrap-grid.md](docs/controls/variable-sized-wrap-grid.md) | `variable_sized_wrap_grid` |
| LayoutPanel | `fluent_layout_panel`, `LayoutPanelSettings`, `LayoutPanelBuilder`, `LayoutPanelLayout`, `NonVirtualizingLayout`, `NonVirtualizingLayoutContext`, `StackLayout`, `UniformGridLayout`, `LayoutOrientation`, `UniformGridLayoutItemsJustification`, `UniformGridLayoutItemsStretch` | [layout-panel.md](docs/controls/layout-panel.md) | `layout_panel` |
| RelativePanel | `fluent_relative_panel`, `RelativePanelSettings`, `RelativePanelBuilder`, `RelativeConstraints` | [relative-panel.md](docs/controls/relative-panel.md) | `relative_panel` |
| WrapPanel | `fluent_wrap_panel`, `WrapPanelSettings`, `WrapPanelBuilder`, `WrapPanelOrientation`, `WrapPanelItemsStretch` | [wrap-panel.md](docs/controls/wrap-panel.md) | `wrap_panel` |
| ComboBox (select only) | `fluent_combo_box` | [combo-box.md](docs/controls/combo-box.md) | `combo_box` |
| AutoSuggestBox | `fluent_auto_suggest_box` | [auto-suggest-box.md](docs/controls/auto-suggest-box.md) | `auto_suggest_box` |
| NumberBox | `fluent_number_box`, `NumberBoxSettings`, `NumberBoxSpinButtonPlacement`, `NumberBoxValidationMode` | [number-box.md](docs/controls/number-box.md) | `number_box` |
| PasswordBox | `fluent_password_box`, `PasswordBoxSettings`, `PasswordRevealMode` | [password-box.md](docs/controls/password-box.md) | `password_box` |
| TextBlock | `fluent_text_block`, `TextBlockSettings`, `TextBlockStyle`, `TextWrapping`, `TextTrimming`, `TextAlignment`, `FontStyle` | [text-block.md](docs/controls/text-block.md) | `text_block` |
| RichTextBlock | `fluent_rich_text_block`, `RichTextBlockSettings`, `RichText`, `RichParagraph`, `RichInline`, `RichRun`, `RichSpan`, `RichHyperlink`, `RichTextStyle`, `TextDecorations` | [rich-text-block.md](docs/controls/rich-text-block.md) | `rich_text_block` |
| RichEditBox | `fluent_rich_edit_box`, `RichEditBoxSettings`, `RichEditSession`, `rich_edit_session`, `rich_edit_session_with_text`, `rich_edit_plain_text`, `rich_edit_set_text`, `rich_edit_set_selection`, `rich_edit_toggle_mark`, `rich_edit_is_mark_active`, `rich_edit_insert_math`, `rich_edit_insert_math_block`, `rich_edit_selected_math`, `rich_edit_is_math_selected`, `rich_edit_replace_math`, `rich_edit_insert_math_input`, `rich_edit_replace_math_input`, `rich_edit_math_in_syntax`, `rich_edit_math_mathml`, `rich_edit_math_linear`, `RichEditMathMode`, `rich_edit_math_mode`, `rich_edit_set_math_mode`, `rich_edit_get_mathml`, `rich_edit_set_mathml`, `rich_edit_set_unicode_math`, `rich_edit_get_unicode_math`, `rich_edit_get_latex`, `rich_edit_delete_selection`, `rich_edit_undo`, `rich_edit_redo`, `rich_edit_save_document`, `rich_edit_restore_document`, `rich_edit_save_document_text`, `rich_edit_restore_document_text` | [rich-edit-box.md](docs/controls/rich-edit-box.md) | `rich_edit_box`, `rich_edit_math` |
| MathBlock | `fluent_math_block`, `MathBlockSettings`, `MathAlignment`, `MathExpression`, `MathSyntax`, `MathDisplayMode`, `MathError`, `MathInput`, `MathInputSyntax`, `read_math_input`, `write_math_input`, `ast_from_latex`, `latex_from_ast`, `ast_from_mathml`, `mathml_from_ast`, `ast_from_unicode_math`, `unicode_math_from_ast`, `math_size`, `typeset`, `draw` | [math-block.md](docs/controls/math-block.md) | `math_block`, `rich_edit_math` |
| TextBox | `fluent_text_box`, `TextBoxSettings` | [text-box.md](docs/controls/text-box.md) | `text_box` |
| ColorPicker | `fluent_color_picker`, `ColorPickerSettings`, `ColorSpectrumShape` | [color-picker.md](docs/controls/color-picker.md) | `color_picker` |
| Popup | `fluent_popup`, `fluent_popup_with_open`, `fluent_popup_with_events`, `PopupSettings`, `PopupEvents`, `PopupPlacementMode`, `LightDismissOverlayMode`, `PopupThemeTransition` | [popup.md](docs/controls/popup.md) | `popup` |
| TeachingTip | `fluent_teaching_tip`, `fluent_teaching_tip_with_open`, `TeachingTipSettings`, `TeachingTipEvents`, `TeachingTipPlacementMode`, `TeachingTipHeroContentPlacementMode`, `TeachingTipTailVisibility`, `TeachingTipCloseReason` | [teaching-tip.md](docs/controls/teaching-tip.md) | `teaching_tip` |
| Border | `fluent_border`, `fluent_border_empty`, `BorderSettings`, `BackgroundSizing`, `BrushTransition` | [border.md](docs/controls/border.md) | `border` |
| Expander | `fluent_expander`, `fluent_expander_with_header`, `ExpanderSettings`, `ExpandDirection` | [expander.md](docs/controls/expander.md) | `expander` |
| SplitView | `fluent_split_view`, `fluent_split_view_with_events`, `SplitViewSettings`, `SplitViewEvents`, `SplitViewDisplayMode`, `SplitViewPanePlacement` | [split-view.md](docs/controls/split-view.md) | `split_view` |

Slider `Ticks` start at the lower bound and keep the maximum reachable even with a short last interval. The default `StepValues` grid remains zero-based.

Canvas is WinUI's absolute-positioning panel: children are placed by `Canvas.Left`, `Canvas.Top` and `Canvas.ZIndex`, measured with unbounded space and never clipped. It reports a 0 × 0 desired size, paints an optional `Panel.Background` (transparent by default), and has no template, visual states or animation, so reactive offsets, stacking and background changes apply immediately. See [canvas.md](docs/controls/canvas.md).

Grid is WinUI's row and column panel: `RowDefinitions` / `ColumnDefinitions` take `Auto`, star and pixel `GridLength` values, `RowSpacing` / `ColumnSpacing`, padding, border brush and thickness, `CornerRadius` and `Background` style it, and each child carries reactive zero-based `row`, `column`, `row_span`, `column_span` and `z_index` placement. Definitions become NSH CSS grid tracks and every child receives explicit grid lines. Empty definitions overlap children in one cell, clamping follows WinUI, and Grid has no template, visual states or animation. See [grid.md](docs/controls/grid.md).

Viewbox is WinUI's content scaler: it measures its single child with unbounded space, then scales it into its own slot by `Stretch` (`None` / `Fill` / `Uniform` / `UniformToFill`) and `StretchDirection` (`Both` / `UpOnly` / `DownOnly`). The scaled result is centered in a larger slot, clipped at the top-left of a smaller one, and reported through an in-flow sizer so auto-sized Viewboxes follow the scaled size. It derives from `FrameworkElement`, not `Control`, and has no template, visual states or animation. See [viewbox.md](docs/controls/viewbox.md).

StackPanel is WinUI's single-line stacking panel: `Orientation` (default `Vertical`) stacks children top to bottom or start to end, `Spacing` (default `0`, negative allowed to overlap) separates visible children, and `Padding`, border brush and thickness, `CornerRadius` and `Background` style the panel. Children keep their desired size along the stacking axis and never shrink; overflowing content is clipped to the panel bounds, hidden children take no space or gap, and StackPanel has no template, visual states or animation. See [stack-panel.md](docs/controls/stack-panel.md).

VariableSizedWrapGrid is WinUI's tile-wrapping panel: children fill fixed-size tiles (`ItemWidth` / `ItemHeight`, defaulting to the first child's desired size) along `Orientation` (default `Vertical`) through a sparse occupancy map, with attached `RowSpan` / `ColumnSpan`, `MaximumRowsOrColumns` (default `-1`), `HorizontalChildrenAlignment` / `VerticalChildrenAlignment` (default `Left` / `Top`) and an optional `Panel.Background`. Children default to Stretch and are centered in larger spanned tiles; overflowing content is clipped to its tile and the panel bounds, unarranged children are hidden, and VariableSizedWrapGrid has no template, visual states or animation. See [variable-sized-wrap-grid.md](docs/controls/variable-sized-wrap-grid.md).

LayoutPanel is WinUI's experimental (`[MUX_PREVIEW]`) composable layout panel: `Layout` (default `null`) delegates measurement and arrangement to a `NonVirtualizingLayout` — either the built-in `StackLayout` / `UniformGridLayout` or a custom layout through `LayoutPanelLayout` and `NonVirtualizingLayoutContext` — while `Padding`, `BorderBrush` / `BorderThickness`, `CornerRadius` and `Panel.Background` style the panel; a `null` layout measures every child with the inner available size and overlaps them in the full inner rectangle. Built-in layouts measure children through requests resolved across reactive commits (NSH has no synchronous MeasureOverride / ArrangeOverride), `UniformGridLayout` covers orientation, min item sizes, row / column spacing, justification, fill / uniform stretch and maximum rows or columns, and children default to Stretch centering inside their slots. LayoutPanel inherits `Panel`, not `Control`, and has no template, visual states or animation. See [layout-panel.md](docs/controls/layout-panel.md).

RelativePanel is WinUI's constraint-based panel: named children are placed with `RightOf` / `LeftOf` / `Above` / `Below`, edge and centre alignments with siblings or the panel, reactive padding, border brush and thickness, `CornerRadius` and `Background`, plus a `z_index` stacking extension. It ports WinUI's `RPGraph` / `RPNode` solver, grows an auto-sized axis from the solved desired extent while bounded axes wrap and clip children to their slots, and has no template, visual states or animation. See [relative-panel.md](docs/controls/relative-panel.md).
WrapPanel is WinUI's flowing wrap panel: children keep their desired size along `Orientation` (default `Horizontal`) and move to a new row or column when the next child does not fit, with `ItemSpacing` and `LineSpacing` (default `0`, negative allowed to overlap), `Padding`, `ItemsStretch` (default `None`; `Last` stretches the last child across the remaining line space) and an optional `Panel.Background`. Children default to Stretch: auto cross sizes fill the line and explicit cross sizes are centered in the line slot; hidden children take no space or spacing, overflowing content is clipped to the panel bounds, and WrapPanel has no template, visual states or animation. See [wrap-panel.md](docs/controls/wrap-panel.md).

RatingControl draws its stars as Fluent System Icons rather than the `RatingItemFontInfo` glyphs, and `RatingItemImageInfo` is not implemented. Values are `-1` for "not rated"; `is_read_only` and `is_clear_enabled` keep WinUI's semantics. See [rating-control.md](docs/controls/rating-control.md).

CalendarDatePicker is a caller-owned date field with the `select a date` placeholder, a default ±100-year range and a proposal-based `change` callback. Its flyout reuses the existing CalendarView and follows WinUI's PopupThemeTransition (367 ms slide, linear 83 ms fade after an 83 ms hold, linear 83 ms fade out), reduced motion, range clamping and flipping. `Calendar::format` formats dates; field states, flyout styling, accessibility gaps and unsupported properties are in [calendar-date-picker.md](docs/controls/calendar-date-picker.md).

DatePicker is a WinUI day/month/year field with localized placeholders and formats, a ±100-year default range and a flyout of looping selectors. Accept commits the preview; Dismiss, Escape and outside presses discard it. The shared picker module implements the 398 DIP presenter, the 32 DIP field and WinUI's PickerFlyoutThemeTransition open animation (250 ms clip expansion computed from the placed flyout's field-centre offset), with immediate close/unmount without the upstream close transition, clamped near-edge placement, interruption handling and reduced motion. Selector arrows reuse the local caret SVGs from CalendarView, sit on an opaque surface with a subtle fill overlay, and hide only when the pointer leaves the column; row hover styling is suppressed while stepping or over the nav zone. See [date-picker.md](docs/controls/date-picker.md).

TimePicker is a WinUI hour/minute/(period) field built on the same shared picker module: localized placeholders, 12/24-hour clocks, `MinuteIncrement` coercion, language-driven column order, previewed looping columns and Accept/Dismiss semantics. Accept commits the preview; Dismiss, Escape and outside presses discard it and close immediately (no close animation), keeping the last preview until unmount so columns do not snap back. The flyout, field, buttons and PickerFlyoutThemeTransition (open-only clip expansion, near-edge clamped offsets, interruption and reduced motion) are shared with DatePicker, including the CalendarView caret SVGs, opaque nav buttons and hover suppression while stepping. See [time-picker.md](docs/controls/time-picker.md).

Flyout is a light-dismiss WinUI Flyout anchored to a button trigger with arbitrary content in a FlyoutPresenter (8 DIP radius, 1 DIP / 2 DIP high-contrast border, 16/15/16/17 padding, 96–456 × 40–758 DIP, 4 DIP gap and margin, 32 DIP shadow, solid acrylic fallback). It supports 13 placement modes including Full, controlled/uncontrolled open, focus registration and return, Escape/outside dismissal that does not pass through to controls underneath, reduced motion and disabled animations. Opening and closing follow WinUI's PopupThemeTransition (±50 DIP slide on the resolved major side over 367 ms cubic-bezier(0.1,0.9,0.2,1.0), delayed 83 ms linear fade-in, 83 ms hold-position fade-out) with interruption handling. `focus_on_open` must be registered explicitly and anchored placement clamps to the display work area; see [flyout.md](docs/controls/flyout.md).

TeachingTip is a WinUI temporary hint rendered in the host window overlay: targeted tips place a tail at the target with 14 placement modes and fallbacks, untargeted tips hug the window edge, with title/subtitle/icon, arbitrary content, edge-to-edge hero content, Action/Close footer buttons and optional light dismiss (window-wide shield, Escape, in-app Acrylic, focus on the first footer button). Opening scales the wrapper (content plus tail slots) from 1% around the placement-specific pivot over 300 ms with `cubic-bezier(0.1,0.9,0.2,1)`; closing contracts to `20/w, 20/h` over 200 ms with `cubic-bezier(0.7,0,1,0.5)`; neither fades opacity, and reduced motion snaps instantly. The shadow is a static 32 DIP approximation (WinUI also animates elevation), and the tip is not a separate native popup. See [teaching-tip.md](docs/controls/teaching-tip.md).

NumberBox uses `f64::NAN` for "no value". `change` is a proposal; only writing it back to `value` keeps it. Inline / Compact spin buttons, expression evaluation, both validation modes and the known deviations are covered in [number-box.md](docs/controls/number-box.md).

PasswordBox is a caller-controlled password field. After the user types from empty, default `Peek` shows a reveal button when the enabled, focused, non-empty field is wider than 70 DIP; pointer hold, `Alt+F8` on Windows, or an assistive invoke paints a read-only plaintext preview over a primary editor that stays masked to UI Automation and clipboard Copy/Cut. Refocusing starts unarmed: clear and retype before revealing. `Hidden` and `Visible` omit the button. `change` is a proposal, and the plain Rust password state is not secure storage; see [password-box.md](docs/controls/password-box.md).

TextBlock is read-only text with the ten WinUI named styles: wrap / trim / max lines, alignment, character spacing, padding and pointer selection. It has no built-in transitions; the supported properties, template defaults and deviations (`WrapWholeWords`, `WordEllipsis`, no `Inlines`) are in [text-block.md](docs/controls/text-block.md).

RichTextBlock describes paragraphs, nested spans, runs, hard breaks, links and inline UI with a static `RichText` / `RichParagraph` / `RichInline` content model, laid out by one NSH text node. `RichTextBlockSettings` adds reactive block properties (size, foreground, trimming, max lines and more), and `selectable` enables text selection. `RichInline::Math` sets a formula written in LaTeX, UnicodeMath or MathML in the same text flow, sharing the paragraph's size and colour and keeping its source in the plain-text projection. It has no built-in transitions and does not edit, independently lay out paragraphs or provide `RichTextBlockOverflow`; see [rich-text-block.md](docs/controls/rich-text-block.md) for limits and verification.

RichEditBox is an editable rich-text field backed by a shared NSH `EditorSession`, with an optional header and placeholder, read-only and disabled states, reactive typography and minimum size, a theme or caller-supplied selection highlight, and the shared Fluent field outline. Starter helpers maintain plain paragraphs, selections and formatting marks (`bold`, `italic`, `underline`, `strike`, `code`, `link`, `highlight`); `change` observes the shared document instead of proposing a string. Formulas are two extension nodes (`mathInline`, `mathBlock`) drawn by a private node view and edited through ordinary transactions: `rich_edit_insert_math` / `rich_edit_insert_math_block` insert, `rich_edit_selected_math` / `rich_edit_replace_math` read and replace, undo, redo and JSON save / restore treat a formula like any other node, and its original text (LaTeX, UnicodeMath or MathML) with its syntax is the only document data. `RichEditMathMode` defaults to `NoMath`; `MathOnly` builds complete UnicodeMath expressions when Space is typed or a formula is pasted, and a real mode switch clears content, selection and undo history like WinUI `SetMathMode`. `rich_edit_get_mathml` / `rich_edit_set_mathml` read and write MathML 3 in math mode, `rich_edit_set_unicode_math` / `rich_edit_get_latex` convert, and every failure leaves the document untouched. This is a library extension, not a WinUI control: WinUI keeps formulas inside its own `RichEditBox` math document model, which has no public API. Like the WinUI template its states are discrete with no built-in transitions; the API subset and limits are in [rich-edit-box.md](docs/controls/rich-edit-box.md).

TextBox is a caller-controlled single- or multi-line field with an optional header, placeholder, clear button and the template's text properties (font size / family / italic / character spacing / foreground / selection highlight). The clear button appears on an enabled, focused, non-empty field; the field grows with its font size and, in multi-line mode, with its content instead of keeping a fixed height. `change` is a proposal, and the deviations are listed in [text-box.md](docs/controls/text-box.md).

ColorPicker is WinUI's hue/saturation spectrum (a box or a ring), value and optional alpha sliders, preview and RGB/HSV/hex text fields, with the visibility switches, alpha toggle, `PreviousColor` split preview and the gallery-style showcase. The spectrum is always drawn at full value and hue is kept separately, so dragging through grey keeps it. `change` is a proposal; the deviations (no horizontal orientation or other spectrum components) are in [color-picker.md](docs/controls/color-picker.md).

Popup is the WinUI primitive for one child shown above window content with no default template or transition: `PlacementTarget`/`DesiredPlacement` placement with RTL-aware modes and two-pass out-of-bounds flipping, offsets added after the flip, light dismiss (outside presses consumed, Escape closes, focus moved into the popup and returned), the `#4D000000` smoke overlay with `Auto`/`On`/`Off` modes, and opt-in `PopupThemeTransition` (367 ms slide along `cubic-bezier(0.1,0.9,0.2,1.0)`, linear 83 ms fade after an 83 ms hold, linear 83 ms fade out without translation, reduced motion). The popup is hosted by an in-window overlay and stays inside the window; see [popup.md](docs/controls/popup.md) for API, state matrix, deviations and animation evidence.

Border is WinUI's decorative container for one child: `Background`, `BackgroundSizing` (`InnerBorderEdge` / `OuterBorderEdge`), `BorderBrush`, `BorderThickness`, `CornerRadius`, `Padding` and an opt-in `BackgroundTransition`. Border and padding reserve layout even with a transparent brush, empty borders measure to border + padding, the child is not clipped to rounded corners, and there is no template, visual state or UIA peer of its own. Only `Background` animates: `BrushTransition` defaults to 150 ms linear RGB (clamped to 1 ms–24 days); a clear target is instant, clear → colour fades in, an interruption restarts the full duration from the current on-screen colour, and reduced motion is instant. `BorderBrush`, geometry and padding change immediately. Deviations (solid `AdaptiveColor` brushes, rectangular hit testing, NSH layout snapping, no `ChildTransitions`) and evidence are in [border.md](docs/controls/border.md).

SplitView is WinUI's pane beside or over content: four display modes (`Overlay`, `Inline`, `CompactOverlay`, `CompactInline`), `Left`/`Right` placement, a 48 DIP compact rail, controlled light dismiss (scrim press, Escape, size change) that `PaneClosing` can veto, and `PaneOpening` / `PaneOpened` / `PaneClosing` / `PaneClosed` events. Overlay panes open over 350 ms and close over 120 ms with `cubic-bezier(0.1,0.9,0.2,1.0)`; inline panes open over 200 ms and close over 100 ms with `cubic-bezier(0.0,0.35,0.15,1.0)` (`CompactInline` closes over 200 ms on the left and 100 ms on the right, as in the template); reduced motion snaps. `OpenPaneLength="Auto"` measures the pane root, and the `focus_return` extension restores focus after a light-dismiss close. Deviations (pane root as the focus stop, no Tab trap, gamepad navigation or outer dismiss layer) are in [split-view.md](docs/controls/split-view.md).

DropDownButton, SplitButton and ToggleSplitButton share a [menu backdrop](docs/controls/drop-down-button.md#落地方式). It blurs the page inside the host window. The whole menu uses a solid fill if it crosses the window edge, transparency is off, or high contrast is active.

For DropDownButton, SplitButton and ToggleSplitButton, `on_open_change` is a request. After the callback, `Some(open)` leaves the decision to the caller; `None` applies the request locally. See [menu state](docs/controls/drop-down-button.md#菜单开合).

### Navigation, Containers & Forms

Standalone targets: `dialog`, `text_input` and `carousel`.

- **NavigationView** ([`src/navigation_view.rs`](src/navigation_view.rs)): Nested destination groups, responsive three-mode pane layout, search, back history, native accessibility, and `navigation_view_with_content_background` with `Palette::content_layer()` to reveal the window backdrop; floating panes use in-app Acrylic with solid accessibility fallbacks.
- **Dialog** ([`src/dialog.rs`](src/dialog.rs)): Native modal dialog following the WinUI `ContentDialog` template and `ContentDialogOpenCloseThemeTransition`: card 320–548 × 184–756 DIP, radius 8, 1 DIP border, 24 DIP padding, with `ContentDialogTopOverlay` and a 1 DIP separator. Open scales 1.05→1.0 over 250 ms `cubic-bezier(0,0,0,1)`, close 1.0→1.05 over 167 ms on the same curve, and the card and smoke layer fade linearly over 83 ms; reduced motion is instant. `fluent_dialog` focuses the primary default action (Accent, leftmost, equal width with Cancel) on every opening; `fluent_dialog_with_settings` with `DialogSettings` / `ContentDialogButton` can hide the primary or Close button and set the default to `None` / `Primary` / `Close`, where `None` uses the Default style for every button and focuses the first command button. A lone button occupies the right half, and hiding both collapses the command area. Escape and back close it, while clicking the smoke layer does not. Hit testing is disabled during exit without disabling the buttons. After unmount, `on_focus_return` reports a focus attempt, not success. Observe `trigger.on_focus_in` for actual keyboard focus. See [Dialog](docs/controls/dialog.md) for the comparison and deviations.
- **TextInput** ([`src/text_input.rs`](src/text_input.rs)): Native single-line editor with controlled value, UTF-16 selection, submission, readonly/disabled states, and password masking (the specimen binds `F2` while focused).
- **Carousel** ([`src/carousel.rs`](src/carousel.rs)): Side previews, arrow-key wrapping, direction reversal and reduced motion. Two or more slides show Default buttons and a counter. The UIA group names the current slide without exposing duplicate previews.
- **Form** ([`src/form.rs`](src/form.rs)): `Field`, `Label`, and `Textarea` validation building blocks.

### Theme, Windowing & Icons

- **Theme & Windowing** ([`src/theme.rs`](src/theme.rs), [`src/window.rs`](src/window.rs)): `FluentTheme` manages palettes, high contrast, and motion preferences; the window API wraps native app startup, custom title bar layout, and system backdrops.
- **Fluent System Icons** ([`src/icons.rs`](src/icons.rs)): Bundles 3,004 icon names and 20,957 SVG variants from Microsoft's MIT-licensed snapshot [`a3de6324`](https://github.com/microsoft/fluentui-system-icons/tree/a3de63245b4fa49c30e20d9838593a105affe774), looked up by exact name, size, style (Regular, Filled, Light, Color), and direction without implicit fallbacks. Regenerate or verify assets with [the icon generator](scripts/generate_icons.py) and the [pinned source archive](https://codeload.github.com/microsoft/fluentui-system-icons/tar.gz/a3de63245b4fa49c30e20d9838593a105affe774) (`python scripts/generate_icons.py <archive.tar.gz> --check`).

## Verification

See [engineering rules](docs/code-standards.md) and the [subsystem map](docs/subsystems/README.md) for contributor guidelines and the full verification matrix.

### Workspace Checks

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo doc --workspace --no-deps --locked
cargo build --workspace --bins --locked
cargo deny --locked check
```

### Windows Automation Probes & Manual Checks

On Windows with Pillow installed, run `python -m unittest discover -s scripts/windows -p test_smoke_session.py -v` to test helper communication and failure cleanup using local subprocesses. No desktop window or Rust build is needed. Each UIA command defaults to a five-second timeout and inherits the earliest enclosing deadline. A timeout identifies the command and terminates the helper. Process cleanup has separate time limits. Synchronous operations such as window capture are outside the UIA timeout.

The Python probes under [`scripts/windows/`](scripts/windows) require an interactive Windows desktop, Pillow, and Windows PowerShell (UI Automation). Each probe launches the target binary, asserts UIA trees and pixel expectations, and saves screenshots:

```powershell
# Specimen probes (see scripts/windows/ for the full list)
python scripts/windows/smoke_button_specimen.py
python scripts/windows/smoke_auto_suggest_box_specimen.py
python scripts/windows/smoke_slider_specimen.py
```

The three probes below build their target with Cargo and read its artifact path unless `--exe` selects a prebuilt file. `artifact.json` in `--out` records the path, hash, workspace revision and build command (null for prebuilt files).

```powershell
python scripts/windows/smoke_dialog_specimen.py
python scripts/windows/smoke_text_input_specimen.py
python scripts/windows/smoke_carousel_specimen.py
```

See the [Windows verification record](docs/validation-windows.md).

## Documentation

- [WinUI Style Guide](docs/winui-style-guide.md)
- [Engineering Rules & Component Inventory](docs/code-standards.md)
- [Subsystem Map](docs/subsystems/README.md)
- [Windows Verification Record](docs/validation-windows.md)
- [GPUI Migration Archive](docs/migration-from-gpui.md)

## License

Licensed under [Apache-2.0](Cargo.toml). Bundled Fluent System Icons assets are subject to their included [MIT license](assets/fluent-icons.LICENSE).
