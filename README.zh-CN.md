# Fluent on Native Shell

[English](README.md) | **简体中文**

**Fluent NSH** 是一个以 Microsoft Fluent 2 / WinUI 3 为设计参考的 Rust 原生桌面组件库，基于 crates.io 发布的 Native Shell（`nsh-*` `0.12.0`）构建。

- **设计基准**：颜色、字体、间距、动效与控件默认值均对照 WinUI 模板，详见 [WinUI 样式规范](docs/winui-style-guide.md) 与 [Fluent token 快照](design/fluent-tokens.json)。
- **平台与当前限制**：
  - **Windows**：已在原生桌面完成交互、无障碍（UI Automation）与像素探针验证；窗口内容默认使用 Segoe UI（WinUI `XamlAutoFontFamily`）。
  - **macOS**：已通过 Apple Silicon 编译检查与部分样张验证，完整桌面交互与像素回归仍在持续完善中；默认跟随系统 UI 字体。
  - 任意元素可通过 `font_family` 覆盖默认字体。历史 GPUI 版本与迁移基线见 [迁移档案](docs/migration-from-gpui.md)。

## 工作区结构

| Crate / 目录 | 说明 |
| --- | --- |
| [`fluent-nsh`](Cargo.toml) | 核心组件库，导出主题、窗口、导航、图标与全部 Fluent 控件 API |
| [`fluent-nsh-showcase`](showcase/Cargo.toml) | 独立单控件样张（无侧栏与外壳），用于逐项对照 WinUI Gallery 页面评审与截图 |

## 快速开始

仓库通过 [`rust-toolchain.toml`](rust-toolchain.toml) 固定 Rust 工具链（`1.98.0`，MSRV `1.97`）。在 Windows 或 macOS 的仓库根目录运行：

### 运行单控件样张（Showcase）

```sh
cargo run -p fluent-nsh-showcase --bin button --locked
cargo run -p fluent-nsh-showcase --bin auto_suggest_box --locked
cargo run -p fluent-nsh-showcase --bin slider --locked
cargo run -p fluent-nsh-showcase --bin number_box --locked
```

所有样张均支持以下主题固定参数，便于视觉对比与截图：

- `--light` / `--dark`
- `--high-contrast-preview`
- `--reduced-motion`

可用 `--bin` 名称见下方组件表。

## 组件与公开 API

### 基础输入与选择控件

| 控件 | 主要 API | 规范文档 | Showcase `--bin` |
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
| ComboBox（只选） | `fluent_combo_box` | [combo-box.md](docs/controls/combo-box.md) | `combo_box` |
| AutoSuggestBox | `fluent_auto_suggest_box` | [auto-suggest-box.md](docs/controls/auto-suggest-box.md) | `auto_suggest_box` |
| NumberBox | `fluent_number_box`, `NumberBoxSettings`, `NumberBoxSpinButtonPlacement`, `NumberBoxValidationMode` | [number-box.md](docs/controls/number-box.md) | `number_box` |
| PasswordBox | `fluent_password_box`, `PasswordBoxSettings`, `PasswordRevealMode` | [password-box.md](docs/controls/password-box.md) | `password_box` |
| TextBlock | `fluent_text_block`, `TextBlockSettings`, `TextBlockStyle`, `TextWrapping`, `TextTrimming`, `TextAlignment`, `FontStyle` | [text-block.md](docs/controls/text-block.md) | `text_block` |
| RichTextBlock | `fluent_rich_text_block`, `RichTextBlockSettings`, `RichText`, `RichParagraph`, `RichInline`, `RichRun`, `RichSpan`, `RichHyperlink`, `RichTextStyle`, `TextDecorations` | [rich-text-block.md](docs/controls/rich-text-block.md) | `rich_text_block` |
| RichEditBox | `fluent_rich_edit_box`, `RichEditBoxSettings`, `RichEditSession`, `rich_edit_session`, `rich_edit_session_with_text`, `rich_edit_plain_text`, `rich_edit_set_text`, `rich_edit_set_selection`, `rich_edit_toggle_mark`, `rich_edit_is_mark_active`, `rich_edit_is_editing_math`, `rich_edit_leave_math`, `rich_edit_math_caret`, `rich_edit_math_wake`, `rich_edit_math_command`, `rich_edit_math_source`, `MathCommand`, `rich_edit_insert_math`, `rich_edit_insert_math_block`, `rich_edit_selected_math`, `rich_edit_is_math_selected`, `rich_edit_replace_math`, `rich_edit_insert_math_input`, `rich_edit_replace_math_input`, `rich_edit_math_in_syntax`, `rich_edit_math_mathml`, `rich_edit_math_linear`, `RichEditMathMode`, `rich_edit_math_mode`, `rich_edit_set_math_mode`, `rich_edit_get_mathml`, `rich_edit_set_mathml`, `rich_edit_set_unicode_math`, `rich_edit_get_unicode_math`, `rich_edit_get_latex`, `rich_edit_delete_selection`, `rich_edit_undo`, `rich_edit_redo`, `rich_edit_save_document`, `rich_edit_restore_document`, `rich_edit_save_document_text`, `rich_edit_restore_document_text` | [rich-edit-box.md](docs/controls/rich-edit-box.md) | `rich_edit_box`, `rich_edit_math`, `rich_edit_math_editor` |
| MathBlock | `fluent_math_block`, `MathBlockSettings`, `MathAlignment`, `MathExpression`, `MathSyntax`, `MathDisplayMode`, `MathError`, `MathInput`, `MathInputSyntax`, `read_math_input`, `write_math_input`, `ast_from_latex`, `latex_from_ast`, `ast_from_mathml`, `mathml_from_ast`, `ast_from_unicode_math`, `unicode_math_from_ast`, `math_size`, `typeset`, `draw` | [math-block.md](docs/controls/math-block.md) | `math_block`, `rich_edit_math` |
| TextBox | `fluent_text_box`, `TextBoxSettings` | [text-box.md](docs/controls/text-box.md) | `text_box` |
| ColorPicker | `fluent_color_picker`, `ColorPickerSettings`, `ColorSpectrumShape` | [color-picker.md](docs/controls/color-picker.md) | `color_picker` |
| Popup | `fluent_popup`, `fluent_popup_with_open`, `fluent_popup_with_events`, `PopupSettings`, `PopupEvents`, `PopupPlacementMode`, `LightDismissOverlayMode`, `PopupThemeTransition` | [popup.md](docs/controls/popup.md) | `popup` |
| TeachingTip | `fluent_teaching_tip`, `fluent_teaching_tip_with_open`, `TeachingTipSettings`, `TeachingTipEvents`, `TeachingTipPlacementMode`, `TeachingTipHeroContentPlacementMode`, `TeachingTipTailVisibility`, `TeachingTipCloseReason` | [teaching-tip.md](docs/controls/teaching-tip.md) | `teaching_tip` |
| Border | `fluent_border`, `fluent_border_empty`, `BorderSettings`, `BackgroundSizing`, `BrushTransition` | [border.md](docs/controls/border.md) | `border` |
| Expander | `fluent_expander`, `fluent_expander_with_header`, `ExpanderSettings`, `ExpandDirection` | [expander.md](docs/controls/expander.md) | `expander` |
| SplitView | `fluent_split_view`, `fluent_split_view_with_events`, `SplitViewSettings`, `SplitViewEvents`, `SplitViewDisplayMode`, `SplitViewPanePlacement` | [split-view.md](docs/controls/split-view.md) | `split_view` |

Slider 的 `Ticks` 模式从较小端点起算，末段不足一格时仍可到最大值。默认 `StepValues` 保留零基点。

Canvas 是 WinUI 的绝对定位面板：子元素按 `Canvas.Left`、`Canvas.Top` 与 `Canvas.ZIndex` 放置，以无限可用空间测量且不被裁剪；自身期望尺寸恒为 0 × 0，可绘制可选的 `Panel.Background`（默认透明），没有模板、视觉状态或动画，因此偏移、层叠与背景的响应式变化即时生效。见 [canvas.md](docs/controls/canvas.md)。

Grid 是 WinUI 的行列布局面板：`RowDefinitions` / `ColumnDefinitions` 接收 `Auto`、星号与像素 `GridLength`，`RowSpacing` / `ColumnSpacing`、内边距、描边颜色与宽度、`CornerRadius`、`Background` 控制外观，每个子元素带可响应式的零基 `row`、`column`、`row_span`、`column_span` 与 `z_index` 放置。定义映射为 NSH CSS grid 轨道，并给每个子元素写入显式网格线；两轴定义都为空时子元素重叠在单格，索引与跨度按 WinUI 规则夹取。Grid 没有模板、视觉状态或动画。见 [grid.md](docs/controls/grid.md)。

Viewbox 是 WinUI 的内容缩放装饰器：以无限可用空间测量单个子元素的自然尺寸，再按 `Stretch`（`None` / `Fill` / `Uniform` / `UniformToFill`）与 `StretchDirection`（`Both` / `UpOnly` / `DownOnly`）缩放并放入自身布局槽。缩放结果在更大的槽中居中、在更小的槽中从左上角裁剪，并通过参与文档流的 sizer 报告缩放后的尺寸，使自动尺寸 Viewbox 跟随缩放结果。它继承 `FrameworkElement` 而非 `Control`，没有模板、视觉状态或动画。见 [viewbox.md](docs/controls/viewbox.md)。

StackPanel 是 WinUI 的单线堆叠面板：`Orientation`（默认 `Vertical`）把子元素从上到下或从起点到终点排列，`Spacing`（默认 `0`，允许负值重叠）分隔相邻可见子元素，`Padding`、描边颜色与宽度、`CornerRadius`、`Background` 控制外观。子元素沿堆叠轴保持期望尺寸、不会收缩，超出面板边界的内容被裁剪，隐藏子元素不占空间也不占间距，StackPanel 没有模板、视觉状态或动画。见 [stack-panel.md](docs/controls/stack-panel.md)。

VariableSizedWrapGrid 是 WinUI 的可变尺寸换行面板：子元素沿 `Orientation`（默认 `Vertical`）通过稀疏占用图填进固定尺寸瓦片（`ItemWidth` / `ItemHeight`，默认取第一个子元素的期望尺寸），支持附加属性 `RowSpan` / `ColumnSpan`、`MaximumRowsOrColumns`（默认 `-1`）、`HorizontalChildrenAlignment` / `VerticalChildrenAlignment`（默认 `Left` / `Top`）与可选的 `Panel.Background`。子元素默认 `Stretch`，显式尺寸较小时在跨行跨列的瓦片中居中；超出瓦片与面板边界的内容被裁剪，无法放入占用图的子元素被隐藏；VariableSizedWrapGrid 没有模板、视觉状态或动画。见 [variable-sized-wrap-grid.md](docs/controls/variable-sized-wrap-grid.md)。

LayoutPanel 是 WinUI 的实验性（`[MUX_PREVIEW]`）可组合布局面板：`Layout`（默认 `null`）把测量与排列委托给一个 `NonVirtualizingLayout`——内置的 `StackLayout` / `UniformGridLayout`，或通过 `LayoutPanelLayout` 与 `NonVirtualizingLayoutContext` 编写的自定义布局——同时由 `Padding`、`BorderBrush` / `BorderThickness`、`CornerRadius` 与 `Panel.Background` 绘制面板外观；`Layout` 为空时按内部可用尺寸测量每个子元素并把它们重叠在完整内部矩形。内置布局通过跨响应式提交兑现的子元素测量请求工作（NSH 没有同步的 MeasureOverride / ArrangeOverride），`UniformGridLayout` 覆盖方向、最小条目尺寸、行列间距、对齐、填充 / 均匀拉伸与最大行列数，子元素默认在槽内按 `Stretch` 居中。LayoutPanel 继承 `Panel` 而非 `Control`，没有模板、视觉状态或动画。见 [layout-panel.md](docs/controls/layout-panel.md)。

RelativePanel 是 WinUI 的相对约束面板：具名子元素通过 `RightOf` / `LeftOf` / `Above` / `Below`、与兄弟或面板的边 / 中心对齐约束定位，可设置响应式的内边距、描边颜色与宽度、`CornerRadius`、`Background`，并提供 `z_index` 层叠扩展。它移植 WinUI `RPGraph` / `RPNode` 求解器：自动尺寸轴按求解出的期望范围撑开，受约束轴限制子元素并让换行文本按剩余宽度换行，没有模板、视觉状态或动画。见 [relative-panel.md](docs/controls/relative-panel.md)。
WrapPanel 是 WinUI 的流式换行面板：子元素沿 `Orientation`（默认 `Horizontal`）保持期望尺寸，下一个子元素放不下时换到新行或新列，支持 `ItemSpacing` 与 `LineSpacing`（默认 `0`，允许负值重叠）、`Padding`、`ItemsStretch`（默认 `None`；`Last` 让最后一个子元素填满行内剩余空间）与可选的 `Panel.Background`。子元素默认 `Stretch`：自动交叉尺寸填满行 / 列，显式交叉尺寸在行 / 列槽内居中；隐藏子元素不占空间也不占间距，超出面板边界的内容被裁剪；WrapPanel 没有模板、视觉状态或动画。见 [wrap-panel.md](docs/controls/wrap-panel.md)。

RatingControl 的星形用 Fluent System Icons 绘制，不是 `RatingItemFontInfo` 的字体字形；`RatingItemImageInfo` 未实现。`-1` 表示「未评级」，`is_read_only` 与 `is_clear_enabled` 保留 WinUI 语义。见 [rating-control.md](docs/controls/rating-control.md)。

CalendarDatePicker 是调用方持有日期的日期字段，占位默认 `select a date`、日期约束默认前后 100 年，`change` 是提案；浮层直接复用现有 CalendarView，带 WinUI PopupThemeTransition（367 ms 位移、延迟 83 ms 后线性 83 ms 淡入、线性 83 ms 淡出）、减少动效、范围限制与上下翻转，字段引用 `Calendar::format` 格式化日期。字段状态、浮层外观、无障碍与未实现属性的差异见 [calendar-date-picker.md](docs/controls/calendar-date-picker.md)。

DatePicker 是 WinUI 的日/月/年字段，带本地化占位与格式、默认前后 100 年范围和循环选择器浮层；Accept 提交预览，Dismiss、Escape 与外部点击丢弃预览。共享 picker 模块实现 398 DIP 浮层、32 DIP 字段和 WinUI PickerFlyoutThemeTransition 打开动画（250 ms 裁剪扩展，裁剪中心按实际放置后的字段中心偏移计算），关闭按项目要求无动画直接卸载，包含近边缘夹取、打开中断与减少动效。上下箭头复用 CalendarView 的本地 caret SVG，按钮底色不透明并叠加悬停/按下填充，仅在指针离开所在列时隐藏；步进与导航区期间抑制行悬停样式。详见 [date-picker.md](docs/controls/date-picker.md)。

TimePicker 是 WinUI 的小时/分钟/（上午下午）字段，复用同一共享 picker 模块：本地化占位、12/24 小时制、`MinuteIncrement` 夹取、按语言决定列顺序、循环选择器预览以及 Accept/Dismiss 语义。Accept 提交预览，Dismiss、Escape 与外部点击丢弃预览并立即关闭（无关闭动画），卸载前保留最后预览以避免选择器回跳。浮层、字段、按钮与 PickerFlyoutThemeTransition（仅打开裁剪扩展、近边缘夹取偏移、中断与减少动效）均与 DatePicker 共享，包括 CalendarView 的 caret SVG、不透明导航按钮与步进期间悬停抑制。详见 [time-picker.md](docs/controls/time-picker.md)。

Flyout 是 WinUI 的轻关闭浮层，锚定在按钮触发器上，用 FlyoutPresenter 承载任意内容（8 DIP 圆角、1 DIP / 高对比度 2 DIP 描边、16/15/16/17 内边距、96–456 × 40–758 DIP、4 DIP 间隙与安全边距、32 DIP 阴影、实色亚克力回退）。支持 13 种放置模式（含 Full）、受控/非受控开合、焦点注册与返回、不穿透下层控件的 Escape/外部轻关闭、减少动效与禁用动画。开合使用 WinUI PopupThemeTransition（按实际主边 ±50 DIP、367 ms、`cubic-bezier(0.1,0.9,0.2,1.0)` 滑入，延迟 83 ms 后线性 83 ms 淡入，关闭保持位移并线性 83 ms 淡出），支持双向中断；`focus_on_open` 需显式注册，锚定放置按显示器工作区夹取，详见 [flyout.md](docs/controls/flyout.md)。

TeachingTip 是渲染在宿主窗口 overlay 内的 WinUI 临时提示：带目标时按 14 种放置模式与回退让尾巴指向目标，无目标时贴窗口边缘；支持标题/副标题/图标、任意内容、贴边 Hero 内容、Action/Close 页脚按钮以及可选的轻关闭（全窗口挡板、Escape、窗口内 Acrylic、打开后聚焦页脚第一个按钮）。打开时围绕放置模式轴心在 300 ms 内从 1% 缩放到 100%（`cubic-bezier(0.1,0.9,0.2,1)`），关闭时在 200 ms 内收缩到 `20/w, 20/h`（`cubic-bezier(0.7,0,1,0.5)`），两者都不做透明度淡出，减少动效时即时到终态。阴影用静态 32 DIP 近似（官方还插值高度），提示不是独立原生弹窗。详见 [teaching-tip.md](docs/controls/teaching-tip.md)。

NumberBox 用 `f64::NAN` 表示「没有值」；`change` 是提案，只有写回 `value` 才会保留。内联 / Compact 步进按钮、表达式求值、两种校验模式与已知偏差见 [number-box.md](docs/controls/number-box.md)。

PasswordBox 是调用方持有值的密码输入框。用户在空值基础上输入后，默认 `Peek` 才会在可用、已聚焦、有值且宽度超过 70 DIP 时显示揭示按钮；按住按钮、Windows 上按住 `Alt+F8` 或辅助技术 `Invoke` 会在主编辑器上方绘制只读明文预览，主编辑器的 UIA 保护及剪贴板 Copy/Cut 路径保持不变。重新聚焦后需要清空并重新输入才能再次揭示。`Hidden` 与 `Visible` 不创建揭示按钮。`change` 是提案，普通 Rust 密码状态不是安全存储；布局、状态矩阵、无障碍与已知偏差见 [password-box.md](docs/controls/password-box.md)。

TextBlock 是只读文本，带 WinUI 的十个命名字体样式：换行 / 截断 / 最大行数、对齐、字距、内边距与指针选择。它没有内置过渡；支持的属性、模板默认值与偏差（`WrapWholeWords`、`WordEllipsis`、不含 `Inlines`）见 [text-block.md](docs/controls/text-block.md)。

RichTextBlock 用 `RichText` / `RichParagraph` / `RichInline` 静态内容模型表达段落、嵌套 span、run、硬换行、链接和内嵌 UI，由单个 NSH 文本节点排版，`RichTextBlockSettings` 提供响应式的字号 / 前景 / 截断 / 行数等块级属性，`selectable` 控制文本选择。`RichInline::Math` 把 LaTeX / UnicodeMath / MathML 原文的公式排进同一文本流，沿用段落字号与文字色，并在纯文本投影里保留源码。没有内置过渡；不提供编辑、独立段落布局或 `RichTextBlockOverflow`，偏差与验证见 [rich-text-block.md](docs/controls/rich-text-block.md)。

RichEditBox 是以共享 NSH `EditorSession` 为权威状态的可编辑富文本字段，带可选标题、占位符、只读 / 禁用态、响应式排版属性和最小尺寸、主题或调用方指定的选区高亮，以及共享 Fluent 输入外壳。辅助入口维护纯文本段落、选区与格式标记（`bold`、`italic`、`underline`、`strike`、`code`、`link`、`highlight`）；`change` 通知共享文档的变化，不是待写回的字符串提案。公式是扩展 schema 里的两个节点（`mathInline`、`mathBlock`），由私有节点视图绘制，通过普通 transaction 编辑：`rich_edit_insert_math` / `rich_edit_insert_math_block` 插入，`rich_edit_selected_math` / `rich_edit_replace_math` 读取与替换，撤销、重做与 JSON 保存 / 恢复都按普通节点处理，节点保存原文（LaTeX / UnicodeMath / MathML）与语法，这是唯一的文档数据。`RichEditMathMode` 默认 `NoMath`，`MathOnly` 在键入空格或粘贴公式时把完整 UnicodeMath 表达式构造成公式节点；真正的模式切换会像 WinUI `SetMathMode` 一样清空内容、选区与撤销历史。`rich_edit_get_mathml` / `rich_edit_set_mathml` 在数学模式下读写 MathML 3，`rich_edit_set_unicode_math` / `rich_edit_get_latex` 做格式转换，失败时不改动文档。Phase 3 给公式节点加入真实 AST 结构光标与矩阵单元编辑：点击分母、根号、上下标或矩阵单元即可进入对应槽，用方向键 / Tab 导航，键入、Backspace、结构命令与增删行列在公式内修改；内部编辑仍走相同的 transaction、撤销与保存格式。`rich_edit_is_editing_math`、`rich_edit_math_caret`、`rich_edit_math_wake`、`rich_edit_math_command` 与 `rich_edit_math_source` 供宿主持有自定义命令工具栏；这是本库自己的编辑器，不是 WinUI 编辑栈。这是库扩展而不是 WinUI 控件：WinUI 把公式放在自己 `RichEditBox` 的数学文档模型里，没有公开 API。与原版 WinUI 模板一样没有内置过渡，状态离散切换；API 子集与限制见 [rich-edit-box.md](docs/controls/rich-edit-box.md)。

TextBox 是调用方持有值的单行 / 多行输入框，带可选标题、占位符、清空按钮，以及模板的字号、字体、斜体、字距、前景色与选中高亮属性。清空按钮在可用、非空且（已聚焦或指针悬停）时出现，悬停与聚焦时文字按模板切到主题墨色、`foreground` 只在静止生效；字段高度随字号增长，多行时随内容增长而不是固定高度。`change` 是提案，偏差与状态矩阵见 [text-box.md](docs/controls/text-box.md)。

ColorPicker 对应 WinUI 的色相 / 饱和度取色面（方盒或圆环）、明度与可选的 Alpha 滑块、预览以及 RGB / HSV / Hex 文本输入，带可见性开关、Alpha 开关、`PreviousColor` 分半预览和 Gallery 式样张。取色面始终按满明度绘制，色相单独保存，拖过灰色不会丢失色相。`change` 是提案；不提供水平方向与其它 spectrum components，偏差见 [color-picker.md](docs/controls/color-picker.md)。

Popup 是 WinUI 的浮层基础控件：单个 `child` 叠在窗口内容之上，没有默认模板与默认过渡；按 `PlacementTarget` / `DesiredPlacement` 放置（支持 RTL 镜像与两轮越界翻转，偏移在翻转后加入），支持轻关闭（消费外部按压、Escape 关闭、焦点移入并在关闭时返回）、`#4D000000` 遮罩与 `Auto` / `On` / `Off` 模式，以及可选的 `PopupThemeTransition`（367 ms `cubic-bezier(0.1,0.9,0.2,1.0)` 位移、延迟 83 ms 后线性 83 ms 淡入、关闭保持位移 0 并线性 83 ms 淡出、减少动效）。弹层由窗口内 overlay 承载并限制在窗口内；API、状态矩阵、偏差与动画证据见 [popup.md](docs/controls/popup.md)。

Border 是 WinUI 的装饰性单子元素容器：支持 `Background`、`BackgroundSizing`（`InnerBorderEdge` / `OuterBorderEdge`）、`BorderBrush`、`BorderThickness`、`CornerRadius`、`Padding` 与可选的 `BackgroundTransition`。描边和内边距始终占用布局（透明描边也占位），空边框量到描边加内边距，子元素不裁剪到圆角，自身没有模板、视觉状态或独立 UIA 节点。只有 `Background` 有过渡：`BrushTransition` 默认 150 ms 线性 RGB（夹取到 1 ms–24 天），全透明目标即时生效，透明 → 颜色淡入，中途改变从当前在屏颜色重播完整时长，减少动效即时；`BorderBrush`、几何与内边距即时更新。笔刷模型（纯色 `AdaptiveColor`）、矩形命中、NSH 布局取整、未实现 `ChildTransitions` 等偏差与实测见 [border.md](docs/controls/border.md)。

SplitView 是面板贴边或其上覆盖内容的 WinUI 控件：四种显示模式（`Overlay`、`Inline`、`CompactOverlay`、`CompactInline`）、`Left` / `Right` 放置、48 DIP 紧凑栏、受控轻关闭（遮罩按压、Escape、尺寸变化，`PaneClosing` 可否决）以及 `PaneOpening` / `PaneOpened` / `PaneClosing` / `PaneClosed` 事件。Overlay 打开 350 ms、关闭 120 ms，`cubic-bezier(0.1,0.9,0.2,1.0)`；内联打开 200 ms、关闭 100 ms，`cubic-bezier(0.0,0.35,0.15,1.0)`（`CompactInline` 关闭左放置 200 ms、右放置 100 ms，与模板一致）；减少动效直接终态。`OpenPaneLength="Auto"` 测量面板根，`focus_return` 扩展在轻关闭后恢复焦点。面板根作为焦点停靠点、无 Tab 陷阱 / 手柄导航 / 外层轻关闭层等偏差见 [split-view.md](docs/controls/split-view.md)。

DropDownButton、SplitButton 与 ToggleSplitButton 共用[菜单背板](docs/controls/drop-down-button.md#落地方式)。菜单在宿主窗口内时模糊下层内容；越过窗口边缘、关闭透明效果或启用高对比度时，整块菜单使用实色。

DropDownButton、SplitButton 与 ToggleSplitButton 的 `on_open_change` 表示请求。回调返回后，`Some(open)` 以调用方为准，`None` 则由组件在本地应用本次请求。详见[菜单开合](docs/controls/drop-down-button.md#菜单开合)。

### 导航、容器与表单

独立样张：`dialog`、`text_input` 和 `carousel`。

- **NavigationView**（[`src/navigation_view.rs`](src/navigation_view.rs)）：支持嵌套分组、响应式三档侧栏、搜索、返回历史、无障碍语义，以及 `navigation_view_with_content_background` + `Palette::content_layer()` 透出窗口材质；浮动侧栏采用窗口内 Acrylic（高对比度或关闭透明效果时实色回退）。
- **Dialog**（[`src/dialog.rs`](src/dialog.rs)）：按 WinUI `ContentDialog` 模板与 `ContentDialogOpenCloseThemeTransition` 实现的原生模态弹窗：卡片 320–548 × 184–756 DIP、圆角 8、1 DIP 描边、24 DIP 内边距，内容区用 `ContentDialogTopOverlay` 与 1 DIP 分隔线。打开缩放 1.05→1.0（250 ms `cubic-bezier(0,0,0,1)`），关闭 1.0→1.05（167 ms 同曲线），卡片与遮罩透明度 83 ms 线性；减少动效即时。`fluent_dialog` 每次打开聚焦默认主操作（Accent、居左，与 Cancel 等宽）；`fluent_dialog_with_settings` + `DialogSettings` / `ContentDialogButton` 支持隐藏主操作或 Close、把默认按钮设为 `None` / `Primary` / `Close`，`None` 时全部使用 Default 外观且初始焦点落到首个命令按钮；单按钮占右半列，无按钮折叠命令区。Escape 与返回键关闭，点击遮罩不关闭；退出期间关闭命中测试但按钮保持可用。卸载后请求回焦，`on_focus_return` 只表示已尝试，实际焦点请用 `trigger.on_focus_in` 观察。对照与偏差见 [Dialog](docs/controls/dialog.md)。
- **TextInput**（[`src/text_input.rs`](src/text_input.rs)）：原生单行输入，支持受控值、UTF-16 选区、提交、只读、禁用及密码遮罩（样张提供聚焦时 `F2` 切换）。
- **Carousel**（[`src/carousel.rs`](src/carousel.rs)）：支持两侧预览、方向键循环切换、反向重定向与减少动效。两页起显示标准 Default 按钮和页码；UIA 组名描述当前页，预览不重复暴露。
- **Form**（[`src/form.rs`](src/form.rs)）：提供 `Field`、`Label`、`Textarea` 表单校验组合。

### 主题、窗口与图标

- **主题与窗口**（[`src/theme.rs`](src/theme.rs)、[`src/window.rs`](src/window.rs)）：`FluentTheme` 统一管理配色、高对比度与动效偏好；窗口 API 封装原生应用启动、自定义标题栏与系统背景材质。
- **Fluent System Icons**（[`src/icons.rs`](src/icons.rs)）：内置 Microsoft MIT 许可快照 [`a3de6324`](https://github.com/microsoft/fluentui-system-icons/tree/a3de63245b4fa49c30e20d9838593a105affe774) 的 3,004 个图标名称、20,957 个 SVG 变体，按精确名称 / 尺寸 / 样式（Regular、Filled、Light、Color）与方向查找，不做隐式替代。可通过 [生成脚本](scripts/generate_icons.py) 与 [固定源码归档](https://codeload.github.com/microsoft/fluentui-system-icons/tar.gz/a3de63245b4fa49c30e20d9838593a105affe774) 重建，或运行 `python scripts/generate_icons.py <archive.tar.gz> --check` 校验生成物。

## 验证

工程规范、验证矩阵与子系统索引见 [工程规范](docs/code-standards.md) 和 [子系统导航](docs/subsystems/README.md)。

### 基础检查

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo doc --workspace --no-deps --locked
cargo build --workspace --bins --locked
cargo deny --locked check
```

### Windows 自动化探针与手动复验

在装有 Pillow 的 Windows 环境中运行 `python -m unittest discover -s scripts/windows -p test_smoke_session.py -v`，可用本地子进程验证助手通信与异常清理，无需打开窗口或构建 Rust 程序。单条 UIA 命令默认限时 5 秒，嵌套等待共用最早的截止时间。超时会终止该助手并报告命令，进程清理另有限时。此限制不涵盖同步的系统截图等操作。

[`scripts/windows/`](scripts/windows) 下的 Python 探针需要交互式 Windows 桌面、Pillow 与 Windows PowerShell（UI Automation）。探针会启动目标进程、校验 UIA 树与像素断言并输出截图：

```powershell
# 单控件样张探针示例（更多脚本见 scripts/windows/）
python scripts/windows/smoke_button_specimen.py
python scripts/windows/smoke_auto_suggest_box_specimen.py
python scripts/windows/smoke_slider_specimen.py
```

这三个探针默认用 Cargo 构建指定样张并读取实际产物路径；可用 `--exe` 指定已构建的文件。`--out` 目录下的 `artifact.json` 记录路径、哈希、工作区基准和本次构建命令（外部产物无构建命令）。

```powershell
python scripts/windows/smoke_dialog_specimen.py
python scripts/windows/smoke_text_input_specimen.py
python scripts/windows/smoke_carousel_specimen.py
```

验证记录见 [Windows 验证记录](docs/validation-windows.md)。

## 文档导航

- [WinUI 样式规范](docs/winui-style-guide.md)
- [工程规范与组件清单](docs/code-standards.md)
- [子系统导航](docs/subsystems/README.md)
- [Windows 验证记录](docs/validation-windows.md)
- [GPUI 迁移档案](docs/migration-from-gpui.md)

## 许可证

本项目采用 [Apache-2.0](Cargo.toml) 许可证；内置 Fluent System Icons 资源遵循其附带的 [MIT 许可证](assets/fluent-icons.LICENSE)。
