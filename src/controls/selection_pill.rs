//! Selection indicator for ComboBox and AutoSuggestBox rows. Visibility and
//! press tracking belong to each list, not to the indicator.

pub(super) const LEFT: f32 = 1.0;
pub(super) const TOP: f32 = 8.0;
/// `ComboBoxItemPillWidth` and `ComboBoxItemPillHeight`.
pub(super) const WIDTH: f32 = 3.0;
pub(super) const HEIGHT: f32 = 16.0;
pub(super) const RADIUS: f32 = WIDTH / 2.0;
/// `ComboBoxItemPillMinScale` and `ComboBoxItemScaleAnimationDuration`.
pub(super) const PRESSED_SCALE: f32 = 0.625;
pub(super) const PRESS_MS: f32 = 167.0;
