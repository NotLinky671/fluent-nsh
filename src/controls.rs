//! Fluent styling over the published NSH base controls.

use nsh_core::prelude::AdaptiveColor;

mod auto_suggest_box;
mod border;
mod button;
mod calendar_date_picker;
mod calendar_view;
mod canvas;
pub use self::calendar_date_picker::{
    CalendarDatePickerSettings, fluent_calendar_date_picker, fluent_calendar_date_picker_with_open,
};
pub use self::calendar_view::{
    CalendarDate, CalendarIdentifier, CalendarLanguage, CalendarSelectionMode,
    CalendarViewSettings, fluent_calendar_view,
};
pub use self::canvas::{CanvasBuilder, CanvasSettings, fluent_canvas};
mod checkbox;
mod color_picker;
mod combo_box;
mod date_picker;
mod drop_down_button;
mod drop_down_chevron;
mod expander;
mod flyout;
mod grid;
mod hyperlink;
mod interaction;
mod layout_panel;
mod math_block;
mod menu;
mod menu_state;
mod number_box;
mod password_box;
mod picker;
mod popup;
mod radio;
mod rating_control;
mod relative_panel;
mod rich_edit_box;
mod rich_edit_math;
mod rich_edit_math_edit;
mod rich_text_block;
mod selection_pill;
mod slider;
mod split_button;
mod split_view;
mod stack_panel;
mod switch;
mod teaching_tip;
mod text_block;
mod text_box;
mod text_field;
mod time_picker;
mod toggle_input;
mod toggle_switch;
mod variable_sized_wrap_grid;
mod viewbox;
mod wrap_panel;

pub use self::auto_suggest_box::{
    AutoSuggestBoxOptions, AutoSuggestItem, AutoSuggestSubmission, fluent_auto_suggest_box,
};
pub use self::border::{
    BRUSH_TRANSITION_DEFAULT_MS, BackgroundSizing, BorderSettings, BrushTransition, fluent_border,
    fluent_border_empty,
};
pub use self::button::{
    ButtonAppearance, REPEAT_DELAY_MS, REPEAT_INTERVAL_MS, fluent_button, fluent_button_with,
    fluent_icon_button, fluent_repeat_button, fluent_repeat_button_with, fluent_toggle_button,
    fluent_toggle_button_with, fluent_toggle_icon_button,
};
pub use self::checkbox::{CheckboxState, fluent_checkbox};
pub use self::color_picker::{ColorPickerSettings, ColorSpectrumShape, fluent_color_picker};
pub use self::combo_box::fluent_combo_box;
pub use self::date_picker::{DatePickerSettings, fluent_date_picker, fluent_date_picker_with_open};
pub use self::drop_down_button::{fluent_drop_down_button, fluent_drop_down_icon_button};
pub use self::expander::{
    ExpandDirection, ExpanderSettings, fluent_expander, fluent_expander_with_header,
};
pub use self::flyout::{
    FlyoutHandle, FlyoutPlacementMode, FlyoutSettings, fluent_flyout, fluent_flyout_with_open,
};
pub use self::grid::{GridBuilder, GridLength, GridSettings, fluent_grid};
pub use self::hyperlink::{fluent_hyperlink, fluent_hyperlink_with};
pub use self::layout_panel::{
    LayoutOrientation, LayoutPanelBuilder, LayoutPanelLayout, LayoutPanelSettings,
    NonVirtualizingLayout, NonVirtualizingLayoutContext, StackLayout, UniformGridLayout,
    UniformGridLayoutItemsJustification, UniformGridLayoutItemsStretch, fluent_layout_panel,
};
pub use self::math_block::{MathAlignment, MathBlockSettings, fluent_math_block};
pub use self::menu::{fluent_menu_item, fluent_menu_item_with_icon};
pub use self::number_box::{
    NumberBoxSettings, NumberBoxSpinButtonPlacement, NumberBoxValidationMode, fluent_number_box,
};
pub use self::password_box::{PasswordBoxSettings, PasswordRevealMode, fluent_password_box};
pub use self::popup::{
    LightDismissOverlayMode, PopupEvents, PopupPlacementMode, PopupSettings, PopupThemeTransition,
    fluent_popup, fluent_popup_with_events, fluent_popup_with_open,
};
pub use self::radio::{
    RadioOption, fluent_radio, fluent_radio_buttons, fluent_radio_buttons_row, fluent_radio_group,
};
pub use self::rating_control::{RatingControlSettings, fluent_rating_control};
pub use self::relative_panel::{
    RelativeConstraints, RelativePanelBuilder, RelativePanelSettings, fluent_relative_panel,
};
pub use self::rich_edit_box::{
    RichEditBoxSettings, RichEditSession, fluent_rich_edit_box, rich_edit_delete_selection,
    rich_edit_get_latex, rich_edit_get_mathml, rich_edit_get_unicode_math, rich_edit_insert_math,
    rich_edit_insert_math_block, rich_edit_insert_math_input, rich_edit_is_editing_math,
    rich_edit_is_mark_active, rich_edit_is_math_selected, rich_edit_leave_math,
    rich_edit_math_caret, rich_edit_math_command, rich_edit_math_in_syntax, rich_edit_math_linear,
    rich_edit_math_mathml, rich_edit_math_mode, rich_edit_math_source, rich_edit_math_wake,
    rich_edit_plain_text, rich_edit_redo, rich_edit_replace_math, rich_edit_replace_math_input,
    rich_edit_restore_document, rich_edit_restore_document_text, rich_edit_save_document,
    rich_edit_save_document_text, rich_edit_selected_math, rich_edit_session,
    rich_edit_session_with_text, rich_edit_set_math_mode, rich_edit_set_mathml,
    rich_edit_set_selection, rich_edit_set_text, rich_edit_set_unicode_math, rich_edit_toggle_mark,
    rich_edit_undo,
};
pub use self::rich_edit_math::RichEditMathMode;
pub use self::rich_edit_math_edit::MathCommand;
pub use self::rich_text_block::{
    RichHyperlink, RichInline, RichParagraph, RichRun, RichSpan, RichText, RichTextBlockSettings,
    RichTextStyle, TextDecorations, fluent_rich_text_block,
};
pub use self::slider::{
    SliderOrientation, SliderSettings, SliderSnapTo, SliderTickPlacement, fluent_slider,
    fluent_slider_with_commit,
};
pub use self::split_button::{
    fluent_split_button, fluent_toggle_split_button, fluent_toggle_split_button_with,
};
pub use self::split_view::{
    SplitViewDisplayMode, SplitViewEvents, SplitViewPanePlacement, SplitViewSettings,
    fluent_split_view, fluent_split_view_with_events,
};
pub use self::stack_panel::{
    StackPanelBuilder, StackPanelOrientation, StackPanelSettings, fluent_stack_panel,
};
pub use self::switch::fluent_switch;
pub use self::teaching_tip::{
    TeachingTipCloseReason, TeachingTipEvents, TeachingTipHeroContentPlacementMode,
    TeachingTipPlacementMode, TeachingTipSettings, TeachingTipTailVisibility, fluent_teaching_tip,
    fluent_teaching_tip_with_open,
};
pub use self::text_block::{
    FontStyle, TextAlignment, TextBlockSettings, TextBlockStyle, TextTrimming, TextWrapping,
    fluent_text_block,
};
pub use self::text_box::{TextBoxSettings, fluent_text_box};
pub use self::time_picker::{
    ClockIdentifier, TimeOfDay, TimePickerSettings, fluent_time_picker,
    fluent_time_picker_with_open,
};
pub use self::toggle_switch::{fluent_toggle_switch, fluent_toggle_switch_with_content};
pub use self::variable_sized_wrap_grid::{
    HorizontalChildrenAlignment, VariableSizedWrapGridBuilder, VariableSizedWrapGridOrientation,
    VariableSizedWrapGridSettings, VerticalChildrenAlignment, fluent_variable_sized_wrap_grid,
};
pub use self::viewbox::{
    Stretch, StretchDirection, ViewboxSettings, fluent_viewbox, fluent_viewbox_empty,
};
pub use self::wrap_panel::{
    WrapPanelBuilder, WrapPanelItemsStretch, WrapPanelOrientation, WrapPanelSettings,
    fluent_wrap_panel,
};

const CLEAR: AdaptiveColor = AdaptiveColor::TRANSPARENT;
