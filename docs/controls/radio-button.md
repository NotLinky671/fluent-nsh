# RadioButton

对应 WinUI 的 `RadioButton` 与 `RadioButtons` 容器（`RadioButton_themeresources.xaml`、`RadioButtons.xaml`、`RadioButtons_themeresources.xaml`）。选项是一个 20 DIP 的圆环加内点：选中态换成强调色圆盘与 `TextOnAccentFillColorPrimary` 点；动效只有两处——点在指针悬停时从 12 长到 14、按下时缩到 10，以及按住未选项时浮现的 `PressedCheckGlyph`（4 → 10 DIP，167 ms），圆环与文字的颜色都是即时切换。外观取值依据见[WinUI 样式规范](../winui-style-guide.md)，逐项像素证据见[Windows 验证记录](../validation-windows.md)。源码在 [`src/controls/radio.rs`](../../src/controls/radio.rs) 与 [`src/controls.rs`](../../src/controls.rs)，回归在 [`scripts/windows/smoke_radio_button_specimen.py`](../../scripts/windows/smoke_radio_button_specimen.py)。

## 入口与参数

### `fluent_radio`

```rust
fluent_radio(
    label: &'static str,
    checked: impl Into<Prop<bool>>,
    disabled: impl Into<Prop<bool>>,
    select: impl Fn() + 'static,
) -> impl IntoElement
```

| 参数 | 类型 | 说明 |
| --- | --- | --- |
| `label` | `&'static str` | 标记右侧的文字。可访问名称由原生单选节点暴露，文字本身对辅助技术隐藏。 |
| `checked` | `impl Into<Prop<bool>>` | 是否选中。单选组只允许一个选项为真，值由调用方持有。 |
| `disabled` | `impl Into<Prop<bool>>` | 可传 `bool` 或响应式值。禁用时使用独立配色，不响应悬停、按压、键盘或辅助技术激活。 |
| `select` | `impl Fn() + 'static` | 未选中项被激活时回调一次；已选中项再次激活不回调（与 NSH 的 `RadioEvent::Change(true)` 一致）。 |

回调被装箱成 `Rc<dyn Fn()>`，因此同一组里的多个 `fluent_radio` 返回值类型相同，可以直接写成数组交给组容器。

### `fluent_radio_buttons` / `fluent_radio_buttons_row`

```rust
fluent_radio_buttons(header: &'static str, options: impl IntoIterator<Item = impl IntoElement>) -> impl IntoElement
fluent_radio_buttons_row(header: &'static str, options: impl IntoIterator<Item = impl IntoElement>) -> impl IntoElement
```

WinUI `RadioButtons` 容器的单列与 `MaxColumns` 横排两种排布：`header` 渲染成 14 DIP 的组标题（空串省略），下边距 8 DIP；单列行距 8 DIP，横排列距 7 DIP。两者内部都是 NSH 的 `radio_group`，所以同组内 Tab 只停靠一次、方向键漫游并选中。

### `fluent_radio_group`

`fluent_radio_group(label, children)` 保留给自定义排版：只提供 `Radiogroup` 角色、可访问名称与方向键漫游，由调用方自行包一层布局。常规用法优先选上面两个容器。

## 样式默认值

| 项 | 值 | 依据 |
| --- | --- | --- |
| 圆环 | 20 × 20 DIP，圆角全圆 | 模板 `RadioButtonSize` 与 `OuterEllipse`。 |
| 描边 | 1 DIP | 模板 `RadioButtonBorderThemeThickness`。 |
| 行最小高度 | 32 DIP | 模板标记格的 `Height="32"`。 |
| 行最小宽度 | 120 DIP | 模板 `RadioButtonMinWidth`。 |
| 最大宽度 | 容器宽度（`max-width: 100%`） | 模板列宽为 `Auto`，行随内容并在容器内换行。 |
| 内边距 | 标记与文字都下移 6 DIP，文字左间距 8 DIP | 模板 `RadioButtonPadding="8,6,0,0"` 落在内容呈现器上。 |
| 标记格 | 20 × 32 DIP，圆环顶对齐 | 模板 `Grid Height="32" VerticalAlignment="Top"`，圆环在格内居中，因此圆心距行顶 16 DIP。 |
| 字号 | 14 DIP | 模板继承的正文样式。 |
| 点 | 元素 12 DIP，可见白点 10 DIP | 模板 `RadioButtonCheckGlyphSize="12"`；该椭圆另带 1 DIP 的 `CircleElevationBorderBrush` 描边，本实现用 1 DIP 同色内缩近似。 |
| 点悬停 | 元素 14 / 可见 12 DIP，250 ms，`cubic-bezier(0,0,0,1)` | `RadioButtonCheckGlyphPointerOverSize` 与 `ControlNormalAnimationDuration` / `ControlFastOutSlowInKeySpline`。 |
| 点按下 | 元素 10 / 可见 8 DIP，同上 | `RadioButtonCheckGlyphPressedOverSize`。 |
| 点禁用 | 元素 14 / 可见 12 DIP，静止 | 模板 `Disabled` 状态把点设为 14。 |
| 按下白点 | 元素 10 / 可见 8 DIP，4 DIP 起步，167 ms，`cubic-bezier(0,0,0,1)` | `PressedCheckGlyph`（`Width`/`Height` 4 → 10、`Opacity` 0 → 1，`ControlFastAnimationDuration` / `ControlFastOutSlowInKeySpline`）。未选中项按住也会出现，背景为 `TextOnAccentFillColorPrimary`。 |
| 组标题 | 14 DIP，下边距 8 DIP | `RadioButtonsHeaderForeground` 与 `RadioButtonsTopHeaderMargin="0,0,0,8"`。 |
| 组行距 / 列距 | 8 / 7 DIP | `RadioButtonsRowSpacing` / `RadioButtonsColumnSpacing`。 |
| 选中切换 | 即时 | 模板用 `KeyTime="0"` 的不透明度切换圆环与点，没有过渡。 |
| 焦点环 | 外描边 2 DIP，偏移 2 DIP，颜色 `ink`（高对比度用 `focus`） | 系统焦点视觉的本地等价实现。 |

应用启用减少动效时，点的尺寸直接落在目标值。

## 状态矩阵

填充是半透明层或强调色，最终颜色取决于背后底色。下表同时给令牌与合成值：浅色按页面 `#F3F3F3`、深色按 `#202020`。

| 状态 | 静止 | 悬停 | 按下 | 禁用 |
| --- | --- | --- | --- | --- |
| 未选填充 | `ControlAltFillColorSecondary`<br>浅 `#06000000` → 237<br>深 `#19000000` → 29 | `ControlAltFillColorTertiary`<br>浅 `#0F000000` → 229<br>深 `#0BFFFFFF` → 42 | `ControlAltFillColorQuarternary`<br>浅 `#18000000` → 220<br>深 `#12FFFFFF` → 48 | `ControlAltFillColorDisabled`<br>透明 |
| 未选描边 | `ControlStrongStrokeColorDefault`<br>浅 `#72000000` → 114<br>深 `#8BFFFFFF` → 139 | 同静止 | `ControlStrongStrokeColorDisabled`<br>浅 `#37000000` → 55<br>深 `#28FFFFFF` → 40 | 同按下 |
| 选中填充与描边 | `AccentFillColorDefault`<br>浅 `#0067C0` → (0, 103, 192)<br>深 `#4CC2FF` → (76, 194, 255) | `AccentFillColorSecondary`<br>90% 不透明度 → (24, 117, 197)<br>深 → (72, 178, 233) | `AccentFillColorTertiary`<br>80% 不透明度 → (49, 131, 202)<br>深 → (67, 162, 210) | `AccentFillColorDisabled`<br>浅 `#37000000` → 191<br>深 `#28FFFFFF` → 67 |

选中态的外圈描边与填充同色，因此看不出边框。禁用且选中时描边也退回 `AccentFillColorDisabled`，退成一个平色圆盘。

点的颜色：

| 状态 | 静止 | 禁用 |
| --- | --- | --- |
| 选中点 | `TextOnAccentFillColorPrimary`<br>浅白、深黑 | 模板只改尺寸；本实现取 `TextOnAccentFillColorDisabled`<br>浅白、深 `#87FFFFFF` |

点的可见直径：静止 10、悬停 12、按下 8、禁用 12 DIP（元素为 12／14／10／14 DIP，各带 1 DIP 同色描边）。按住未选项时另有一枚 `PressedCheckGlyph` 白点从 4 DIP 长到 10 DIP（可见 8 DIP），松开后随选中态切回常驻点；按住已选项时按下点不出现（`CheckStates.Checked` 把它置 0），只有常驻点从悬停的 12 DIP 收到 8 DIP。普通主题的文字在静止、悬停、按下都保持 `TextFillColorPrimary`，禁用切到 `TextFillColorDisabled`（浅 `#5C000000` / 深 `#5DFFFFFF`）；行本身不画背景。

## 边框

| 状态 | 未选 | 选中 | 高对比度 |
| --- | --- | --- | --- |
| 静止 | `ControlStrongStrokeColorDefault` 1 DIP | 与填充同色 | 未选用 ButtonText，选中用 Highlight |
| 悬停 | 同静止 | 与悬停填充同色 | 未选用 Highlight |
| 按下 | `ControlStrongStrokeColorDisabled` | 与按下填充同色 | 未选用 HighlightText |
| 禁用 | `ControlStrongStrokeColorDisabled` | `AccentFillColorDisabled` | 用 GrayText |

高对比度下行背景为 Window；标签用 ButtonText，禁用标签用 GrayText。未选圆环：静止 ButtonFace 填充 / ButtonText 描边，悬停 HighlightText / Highlight，按下 HighlightText / HighlightText，禁用 Window / GrayText。选中圆环：静止 HighlightText 填充 / Highlight 描边、点 Highlight，悬停 ButtonFace / ButtonText、点 ButtonText，按下 ButtonFace / ButtonFace、点 ButtonText，禁用 Window / GrayText、点 GrayText。

## 动画

动效分两处。内点的尺寸：`ControlNormalAnimationDuration`（250 ms）配 `ControlFastOutSlowInKeySpline`（`cubic-bezier(0, 0, 0, 1)`），静止 12 → 悬停 14 → 按下 10 DIP；实现上是 12 DIP 的元素（1 DIP 同色描边让可见白点收到 10 DIP）做 `scale(1.0)`、`scale(14/12)`、`scale(10/12)` 的 `transform` 过渡，悬停与按压分别来自组状态 `group_hover_named` / `group_active_named`；同一时刻只会应用一个 scale 值，按下自然覆盖悬停。按住时浮现的白点（`PressedCheckGlyph`）用 `ControlFastAnimationDuration`（167 ms）同一组缓动，从 `scale(4/10)` 与 `opacity(0)` 一起过渡到 `scale(1.0)`、`opacity(1.0)`；它只给未选项，已选项按下时不出现（模板 `CheckStates.Checked` 把它的 `Opacity` 置 0，否则第二枚圆片会盖在常驻点上、1 DIP 描边还会在白色中心切出一圈浅色环）。模板里它的 `Opacity` 是 `KeyTime="0"` 瞬时切换，本实现把不透明度并进同一条 167 ms 过渡，视觉上更快、更连贯。禁用项不进入组状态，直接静止在 14。选中与取消选中用不透明度即时切换，不做颜色过渡。减少动效时过渡时长取 0。

## 已知偏差

- 圆点的描边没有复制 `CircleElevationBorderBrush` / `AccentControlElevationBorderBrush` 的渐变；这两个资源在 WinUI 里是 `LinearGradientBrush`，本实现用 1 DIP 内缩边框代替（颜色取圆环按下时的填充），所以点的可见直径比元素小 2 DIP。
- `PressedCheckGlyph` 的边框同样用圆环按下填充近似 `CircleElevationBorderBrush`；模板里它从 4 DIP 开始、`Opacity` 瞬时出现，本实现从 4 DIP 起步同时淡入，167 ms 长到 10 DIP。
- 模板的 `Disabled` 状态只把点缩到 14、不改点的颜色；本实现把禁用选中项的点改用 `TextOnAccentFillColorDisabled`（浅白、深 `#87FFFFFF`），避免深色主题里黑点压在淡描边上几乎看不见。
- 鼠标点击能选中，但不会把键盘焦点移到该选项上（NSH 的 `radio` 元素在按压时不请求焦点）；Tab 仍按组停靠一次，方向键漫游与选中正常。点击改变选中后，组的 Tab 停靠项不会跟到新选项。
- 禁用项在 UIA 里仍报 `IsKeyboardFocusable = true`，只有 `IsEnabled = false` 生效。
- 组容器只提供单列与横排两种排布，没有复制 `ColumnMajorUniformToLargestGridLayout` 的等宽列与 `MaxColumns` 自动换列。
- 标签是 `&'static str`，不支持运行时生成的字符串；也没有 `ItemsSource` / `SelectedIndex` 绑定，选中值由调用方持有。
- 焦点使用 Fluent NSH 共用焦点环，不逐像素复制 WinUI 系统焦点的横纵边距。
- 系统强调色的动态读取待实现，沿用 `#0067C0` 与 `#4CC2FF`。

## 验证

[独立 RadioButton 探针](../../scripts/windows/smoke_radio_button_specimen.py)按 WinUI Gallery 的 RadioButton 页复现两个示例：`Options:` 组加一行选中结果文字，以及 Background / Border 两个横排组驱动同一块颜色预览；另加禁用、禁用选中与 260 DIP 换行三组用例。断言覆盖圆环与点的几何、选中三态的强调色深浅与可见点直径 10/12/8、按住时的 8 DIP 白点、未选三态的填充与描边、点击按下与松开选中、Tab 进入组后方向键的漫游与选中、禁用项不被激活、颜色预览的像素与状态文字，以及深色、高对比度（HighlightText 填充 / Highlight 描边与点）、减少动效三种渲染。四张截图（浅色、深色、高对比度、减少动效）落在 `target/windows-radio-button-specimen/`。环境和结果见[Windows 验证记录](../validation-windows.md)。

## 用法

```rust
// 组容器：标题 + 单列选项，选中值由调用方持有
let delivery = signal("Standard");
let option = move |label: &'static str, disabled: bool| {
    fluent_radio(
        label,
        computed(move || delivery.get() == label),
        disabled,
        move || delivery.set(label),
    )
};
fluent_radio_buttons(
    "Options:",
    [option("Option 1", false), option("Option 2", false), option("Option 3", false)],
);

// WinUI Gallery 的颜色示例：横排三列，两个组共享一块预览
fluent_radio_buttons_row("Background", [
    fluent_radio("Green", computed(move || background.get() == "Green"), false, move || background.set("Green")),
    fluent_radio("Yellow", computed(move || background.get() == "Yellow"), false, move || background.set("Yellow")),
    fluent_radio("White", computed(move || background.get() == "White"), false, move || background.set("White")),
]);

// 禁用：独立的禁用配色，不会响应指针或辅助技术激活
fluent_radio("Unavailable option", false, true, || {});

// 长标签在固定宽度容器里换行，圆环保持在行顶
view().w(px(260.0)).child(fluent_radio(
    "A label that needs more than one line to fit the column",
    false,
    false,
    || {},
));
```
