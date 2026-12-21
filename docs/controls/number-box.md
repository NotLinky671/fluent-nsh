# NumberBox

对应 WinUI 的 `NumberBox`（[`NumberBox.xaml`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/NumberBox/NumberBox.xaml) 的 `DefaultNumberBoxStyle` 与 [`NumberBox_themeresources.xaml`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/NumberBox/NumberBox_themeresources.xaml)，上游快照 `144a053ce9cff0862b425a468cf5621a22bc598c`）。外观按官方模板复刻：32 DIP 的字段、4 DIP 圆角、10 / 6 DIP 的文本内边距、72 DIP 的内联按钮列，以及 Compact 模式下贴在字段下方的两枚 36 DIP 按钮浮层；字段静止时的描边按 `TextControlElevationBorderBrush` 在底部 2 DIP 由软端渐深到强端；步进按钮静止透明、无描边、只显示箭头，仅在指针悬停或按下时显示很浅的 `subtle_fill_*` 填充，与官方一致。步进与指示字形优先画 `SymbolThemeFontFamily` 在本机的解析结果——Segoe Fluent Icons 的 `E70E` / `E70D` / `EC8F` 字符（本机 WinUI Gallery 实测同尺寸）；系统没有这个字族或其中缺字（如 Windows 10）以及非 Windows 上，退回内置 Fluent System Icons 的同义图标。是否可用由 Windows 的 DirectWrite 逐字符查询一次并缓存，不按系统版本猜。本实现保留 `Minimum` / `Maximum` / `SmallChange` / `LargeChange` / `SpinButtonPlacementMode` / `IsWrapEnabled` / `AcceptsExpression` / `ValidationMode` 结构；文本域直接用 NSH 的单行 `input()`，配色与外壳由本库绘制。独立样张在 [`showcase/src/bin/number_box.rs`](../../showcase/src/bin/number_box.rs)，把 WinUI Gallery NumberBox 页的八个案例排成两列紧凑网格：每个字段只带一行实时输出，不放卡片标题或说明文字；`--probe` 页的十个命名字段留给探针。逐项证据见 [Windows 验证记录](../validation-windows.md)。源码在 [`src/controls/number_box.rs`](../../src/controls/number_box.rs)，回归在 [`scripts/windows/smoke_number_box.py`](../../scripts/windows/smoke_number_box.py)，步进按钮底色过渡的逐像素采样在 [`smoke_number_box_motion.py`](../../scripts/windows/smoke_number_box_motion.py)。

## 入口与参数

### `fluent_number_box`

```rust
fluent_number_box(
    header: impl Into<Prop<Option<SharedString>>>,
    value: impl Into<Prop<f64>>,
    settings: NumberBoxSettings,
    change: impl Fn(f64) + 'static,
) -> View
```

`value` 由调用方持有，`f64::NAN` 是 WinUI 的「没有值」：字段与文本为空、显示占位符、两枚步进按钮禁用、无障碍范围消失，清空文本提交 `NaN`。`change` 提出下一个数（对应 WinUI 的 `Value` 写入与 `ValueChanged`）：在提交文本、按步进按钮或键、聚焦时滚轮、以及辅助技术的 `increment` / `decrement` 动作时调用；结果与当前显示值相同时不调用（两个 `NaN` 视为相等）。

打字不是提交：草稿只在 Enter、失焦与步进之前校验。提交的提案在渲染结束后如果没有得到调用方写回，就回落到 `value` 的值——这一帧显示提案，下一帧显示调用方给出的数，和 [Slider](slider.md) 的受控模型一致。只有调用 `value.set(next)` 才会让字段保留新值。

`header` 显示在字段上方，同时也是辅助技术名称；`None` 或空串隐藏标题。没有标题时，使用 `.optional_label(...)` 给返回的 `View` 命名。

### `NumberBoxSettings`

| 方法 | 类型 | 默认 | 说明 |
| --- | --- | --- | --- |
| `min` | `impl Into<Prop<f64>>` | `-f64::MAX` | `Minimum`。非有限值回退到默认端点；与 `max` 相交时较低者作下界（见[已知偏差](#已知偏差)）。 |
| `max` | `impl Into<Prop<f64>>` | `f64::MAX` | `Maximum`。 |
| `range` | `(min, max)` | — | 一次设置两端。 |
| `placeholder` | `impl Into<Prop<SharedString>>` | `""` | `PlaceholderText`。没有值或文本为空时显示；禁用时用禁用色。 |
| `small_change` | `impl Into<Prop<f64>>` | `1.0` | `SmallChange`：两枚按钮、上下方向键、滚轮与辅助技术步进使用的量；`NaN` 步进被忽略。 |
| `large_change` | `impl Into<Prop<f64>>` | `10.0` | `LargeChange`：`PageUp` / `PageDown` 使用的量。 |
| `spin_button_placement` | `impl Into<Prop<NumberBoxSpinButtonPlacement>>` | `Hidden` | `SpinButtonPlacementMode`。`Hidden` 无按钮、`Compact` 聚焦时在字段下方弹出按钮、`Inline` 常驻右侧。 |
| `inline_spin_buttons` / `compact_spin_buttons` | — | — | 设置对应摆放方式的快捷写法。 |
| `wrap` | `impl Into<Prop<bool>>` | `false` | `IsWrapEnabled`：步进越过边界时跳到另一端。 |
| `accepts_expression` | `impl Into<Prop<bool>>` | `false` | `AcceptsExpression`：提交时把文本当作算式求值（见[交互与键盘](#交互与键盘)）。 |
| `validation_mode` | `impl Into<Prop<NumberBoxValidationMode>>` | `InvalidInputOverwritten` | `ValidationMode`。`Disabled` 把越界与非法文本的取舍交给 `change`。 |
| `disabled` | `impl Into<Prop<bool>>` | `false` | `IsEnabled=false`：不取焦点、不响应按键、指针、滚轮与辅助技术动作，切到禁用配色。 |

`NumberBoxSpinButtonPlacement` 的变体为 `Hidden`、`Compact`、`Inline`；`NumberBoxValidationMode` 的变体为 `InvalidInputOverwritten`、`Disabled`。每个字段都是 `Prop`，可以在运行时跟随信号改变。

字段填满父容器宽度并保底 120 DIP（`NumberBoxMinWidth`）。需要固定宽度时用定宽容器包住它：

```rust
view().w(px(200.0)).child(fluent_number_box(header, value, settings, change))
```

返回 `View`，可以继续链式设置宽度、外边距或无障碍属性。

## 样式默认值

| 项 | 值 | 依据 |
| --- | --- | --- |
| 字段 | 高 32 DIP，圆角 4 DIP，1 DIP 描边 | `TextControlThemeMinHeight`、`ControlCornerRadius`、`TextControlBorderThemeThickness`。 |
| 字段描边渐变 | 静止时整圈 `ControlStrokeColorDefault`，底部 2 DIP 由该软端渐深到 `ControlStrongStrokeColorDefault`（最后 1 DIP 保持强端） | TextBox 模板的 `TextControlElevationBorderBrush`：`MappingMode="Absolute"`、`StartPoint="0,0"`、`EndPoint="0,2"` 的竖向 `LinearGradientBrush`，经 `ScaleY=-1 CenterY=0.5` 翻到底缘；停靠点 0.5 = 强端、1.0 = 软端。画法见[状态矩阵](#状态矩阵)。聚焦时由独立的两 DIP `focus_stroke` 叠加层按同一圆角弧线收尾。 |
| 最小宽度 | 120 DIP，默认横向拉伸 | `NumberBoxMinWidth` 与模板的 `HorizontalAlignment="Stretch"`。 |
| 标题 | 14 DIP 文本，20 DIP 行高，下间距 8 DIP | 模板 `HeaderContentPresenter` 的 `TextBoxTopHeaderMargin="0,0,0,8"`，字体继承正文样式。 |
| 文本内边距 | 左 10，右 6；Compact 右 26；Inline 右 72 | `TextControlThemePadding` 的左右值；`SpinButtonsColumn` 在 `SpinButtonsVisible` 状态宽 72；`NumberBoxPopupIndicatorMargin` 右 8 加 12 DIP 图标。 |
| 字号 / 字重 | 14 DIP，常规 | `ControlContentThemeFontSize` 与模板继承的 `ContentControlThemeFontFamily` / 字重。 |
| 焦点底边 | 聚焦且可用时底边 2 DIP，其余边 1 DIP | `TextControlBorderThemeThicknessFocused="1,1,1,2"` 与 TextBox 的 `Focused` 视觉状态。 |
| 内联按钮 | 32 × 24 DIP，上边距 4，右距 4，两枚间隔 4；圆角 4；无描边；14 DIP 箭头 | `NumberBoxSpinButtonStyle`（`MinWidth=32`、`Padding=0`、`FontSize=12`）加模板 `Margin="4"` 与 `Margin="0,4,4,4"`；72 DIP 列表 = 4 + 32 + 4 + 32。模板在 `UpSpinButton` / `DownSpinButton` 上把 `FontSize` 局部设为 `{TemplateBinding FontSize}`（控件默认 14），覆盖样式里的 12。`BorderThickness="0,1,1,1"` 会把 `RepeatButtonBorderBrush` 重定向到透明的 `TextControlButtonBorderBrush`（见[状态矩阵](#状态矩阵)）。 |
| 内联按钮字形 | Segoe Fluent Icons `E70E` / `E70D`（`Content` 的 `SymbolThemeFontFamily` 字符），14 DIP；字族缺失或缺字（含非 Windows）时用 Fluent System Icons `chevron_up` / `chevron_down` 的 16 px 版缩到同尺寸（150% 下墨迹 13 × 8 px），最后退回箭头字符 | 模板 `UpSpinButton` / `DownSpinButton` 的 `Content`。Windows 直接绘制该字符；本机 WinUI Gallery 3.0.4.0 在 150% DPI 下的内联箭头墨迹为 15 × 8 px，与本实现一致。 |
| Compact 指示 | Segoe Fluent Icons `EC8F`（上下双箭头的菱形），12 DIP；右距 8 DIP，字段内垂直居中；始终显示（包括未聚焦） | `NumberBoxPopupIndicatorMargin="0,0,8,0"` 与内层 TextBox 模板的 `PopupIndicator`（`Content="&#xEC8F;"`、`FontSize=12`、`SymbolThemeFontFamily`）；字族缺失或缺字（含非 Windows）时用 Fluent System Icons `chevron_up_down` 缩到 12 DIP（150% 下墨迹 9–10 × 14 px），最后退回 `↕`。它不进无障碍树、不接收指针。 |
| Compact 浮层内容 | 两枚 36 × 36 DIP 按钮纵向排列，间隔 4 DIP；浮层内边距 6 DIP、圆角 8 DIP、1 DIP 外框；按钮无描边 | `PopupContentRoot` 的 `Padding="6"` 与 `BorderThickness="1"`，`PopupUpSpinButton` / `PopupDownSpinButton` 为 36×36、`Margin="0,0,0,4"`，`OverlayCornerRadius`。 |
| 浮层位置 | 锚定字段下方右侧，安全边距 8 DIP | 由 NSH `overlay()` 实现；模板用 `UpDownPopup` 的 `VerticalOffset=-27` / `HorizontalOffset=-21`（相对按钮列原点），两种坐标算法不逐像素相同。 |
| 浮层阴影 | 海拔 Z = 16，主题 flyout 阴影配方 | `NumberBoxPopupShadowDepth=16` 与 `ApplyElevationEffect`；对应本库 `theme_shadow(style, 16)`。 |
| 浮层配色 | 背景 `surface`，描边 `flyout_edge()` | `NumberBoxPopupBackground`（Acrylic 材质的实色回退）与 `NumberBoxPopupBorderBrush` / `SurfaceStrokeColorFlyoutBrush`。 |
| 浮层字号 / 字形 | 16 DIP，Segoe Fluent Icons `E70E` / `E70D`（字族缺失或缺字同上回退，150% 下墨迹 14 × 8 px） | `NumberBoxPopupSpinButtonStyle` 的 `FontSize=16` 与模板的 `Content`。 |

## 状态矩阵

下表给实现使用的 `Palette` 令牌。浅色 / 深色与高对比度由 `FluentTheme` 提供；高对比度时字段描边用 `ink`、底边仍用 `focus`，浮层外框仍用 `flyout_edge()`；步进按钮在所有主题下都不画描边。

| 状态 | 静止 | 指针悬停 | 聚焦 | 按钮按下 | 禁用 |
| --- | --- | --- | --- | --- | --- |
| 字段填充 | `control_fill` | `control_fill_hover` | `surface` | 同聚焦（按下发生在按钮上） | `control_fill_disabled` |
| 字段描边 | `TEXT_FIELD_EDGE` 整圈 1 DIP；底部 2 DIP 由软端渐入 `TEXT_FIELD_EDGE_STRONG`（见下） | 同静止（渐变随填充保留） | `focus_stroke` 叠加两 DIP 底带并沿圆角逐行收尾；其余边 1 DIP（`CONTROL_EDGE`；无渐变叠加） | 同聚焦 | 全部 `CONTROL_EDGE` 1 DIP（无渐变叠加） |
| 文本 | `ink` | `ink` | `ink` | `ink` | `disabled_text` |
| 占位符 | `muted` | `muted` | `muted` | `muted` | `disabled_text` |
| 光标 / 选区 | — | — | 光标 `ink`，选区 `focus` | — | 不显示光标 |
| 步进按钮底 | 透明（露出字段面） | `subtle_fill_hover` | 透明（同静止） | `subtle_fill_pressed` | 透明（不响应） |
| 步进按钮字形 | `muted` | `muted` | `muted` | `muted` | `muted` |
| 步进按钮描边 | 无 | 无 | 无 | 无 | 无 |

步进按钮的填充沿用上游 `TextControlButtonBackground*` 的层次：静止与禁用透明，露出字段表面；指针悬停时叠 `subtle_fill_hover`，按下时叠 `subtle_fill_pressed`（对应 WinUI 的 `SubtleFillColorSecondary` / `SubtleFillColorTertiary`），高对比度同样直接用字段同表的系统 `subtle_fill_*` 令牌，不另叠墨色。填充叠在字段当前的底色之上，所以悬停于按钮时字段也同时进入其 `control_fill_hover` 状态。

步进按钮（内联与浮层）不画描边。上游模板虽给 `NumberBoxSpinButtonStyle` 设了 `BorderThickness="0,1,1,1"`、高对比度下给浮层按钮设了 2 DIP，但模板把 `RepeatButtonBorderBrush` 重定向到 `TextControlButtonBorderBrush`，而 `TextControlButtonBorderBrush` 在浅色、深色与高对比度字典里都是透明的 `SystemControlTransparentBrush`（`generic.xaml`）。所以按钮外观只有箭头与圆角 hover / pressed 填充，没有独立底板、方框或描边，与 WinUI Gallery 的 NumberBox 截图一致。

字段的静止描边按上游 `TextControlElevationBorderBrush` 画成一条垂直渐变，而不是两块纯色边。NSH 的边框每边只能取一个颜色，圆角描边又沿对角线拼成，直接给底边换色会在圆角断面露出色差；所以实现分两层：`chrome` 用 NSH 的圆角描边整圈画 1 DIP 的 `TEXT_FIELD_EDGE`（四边同一软端，圆角是一条完整抗锯齿弧），上面再叠一层只补足底部所缺透明度的渐变——底缘 2 DIP 的带状区（左右各让开 4 DIP 圆角，`GradientKind::Linear { angle: deg(180.0) }`）由透明渐变到 `TEXT_FIELD_EDGE_FADE`，两枚 8 DIP 圆盘各被 `mask_radial` 裁出内半径 3 DIP、羽化到 3.1 DIP 的弧环，再由 `rounded_bl` / `rounded_br` 加 `overflow_hidden` 裁成四分之一圆。补量按 `(strong - soft) / (1 - soft)` 定义，`Palette::TEXT_FIELD_EDGE_FADE` 由 `TEXT_FIELD_EDGE` 与 `TEXT_FIELD_EDGE_STRONG` 推出（浅色 95/229，深色 121/237）：软端与补量合成正好落在强端，所以最底一行等于 `TEXT_FIELD_EDGE_STRONG` 叠在字段填充上的结果。叠加层不接收指针，也不进无障碍树。聚焦状态不再依赖 NSH 的 per-side `border_b=2` 取整，而是由 `focus_stroke` 用两 DIP 实色底带和两个 `mask_radial` 四分之一圆角叠加层收尾，避免底边最后一两个设备像素方形伸入右下圆角；禁用与高对比度仍由 `chrome` 画纯色描边。150 % DPI 实测（红通道）：浅色 / 减少动效端点按页面基准预合成为约 229 → 134；深色上边 40、32（字段面 24），底边 63、136、150；高对比度四边同为 255、128 / 128、255，没有渐变；聚焦时底边为 3 px 的 `focus`（浅色 RGB (15,108,189)），右下角逐行收短，其余三边是 `CONTROL_EDGE` 抗锯齿软环。

可选性（`#` 为聚焦的字段）：底部 2 DIP 的 `focus` 下划线是字段的聚焦指示；步进按钮是 `focusable=false` 的可点区域，不占 Tab 停点，也不画独立焦点环。禁用时字段不能取得焦点，文本不可编辑。

## 动画

`NumberBox.xaml` 与 `NumberBox_themeresources.xaml` 自身没有 `BrushTransition`、`Storyboard` 或 `ThemeTransition`：字段描边与填充、文本颜色都是离散切换，浮层的开合也只改 `IsOpen`（`OnNumberBoxGotFocus` / `LostFocus`），不带进出场动画。但两块步进按钮都以 `DefaultRepeatButtonStyle` 为基（[`RepeatButton_themeresources.xaml`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/CommonStyles/RepeatButton_themeresources.xaml)），该模板在 `ContentPresenter` 上带 `BrushTransition Duration="0:0:0.083"`；上游按钮底色（`TextControlButtonBackground` → `…PointerOver` → `…Pressed`）的切换因此是 83 ms 的线性过渡。本实现在步进按钮的悬停 / 按下填充上沿用这个时长与线性特征（`transition_colors().duration(...).ease_linear()`，与 Button 的填充过渡同形）：

| 触发 · 起态 → 终态 | 层与属性、起止值 | 延迟、时长、曲线 | 中断策略 / 减少动效终态 | 上游依据 · 实测（浅色 150 % DPI） |
| --- | --- | --- | --- | --- |
| 步进按钮悬停进入 / 离开 | 按钮底 `background`：透明 ↔ `subtle_fill_hover`（高对比度同令牌，叠在字段的 `control_fill_hover` / `surface` 之上） | 触发即开始，83 ms，线性 | 中途反向从当前插值折返，不先跳到终态；`--reduced-motion` 时长 0，瞬切；卸载即丢弃 | RepeatButton 模板 `BrushTransition`。逐像素红通道：255 → 依次经 252、251、250、249、248、247、246、245、244 → 243（首变化 5.1 ms，稳定 103.0 ms）；离开 243 → 246、247、… → 255（首变化 5.5 ms，回到 255 于 101.6 ms）；中途移开 252 → 255（4.6 ms 回到 255），未到悬停终值 243。 |
| 步进按钮按下 / 松开 | 同上：悬停值 ↔ `subtle_fill_pressed`（高对比度同令牌；浅色 `subtle_fill_pressed` 比 `subtle_fill_hover` 更浅，符合上游 `SubtleFillColorTertiary` 比 `…Secondary` 更淡的顺序） | 触发即开始，83 ms，线性 | 同左；减少动效瞬切 | 同上。按下 243 → 244 → 245 → 246（首变化 31.6 ms，92.6 ms 到 246）；松开 246 → 245 → 244 → 243（首变化 30.2 ms，84.4 ms 到 243）。 |
| 字段聚焦 / 失焦、指针悬停 | 底边 1 ↔ 2 DIP 与颜色，字段填充 `control_fill` ↔ `surface` / `control_fill_hover` | 立即 | 无过渡；减少动效相同 | TextBox 的 `Focused` / `PointerOver` 视觉状态，没有可插值属性。 |
| Compact 浮层开 / 合 | 显隐（`when(popup_open)`），无透明度、位移或缩放 | 立即 | 无过渡；减少动效相同 | `OnNumberBoxGotFocus` / `LostFocus` 只设 `IsOpen`；模板无 `PopupThemeTransition`。Escape 不回退浮层（WinUI 只在失焦时关闭），只把草稿文本恢复为当前值。 |

中间态证据来自 [`smoke_number_box_motion.py`](../../scripts/windows/smoke_number_box_motion.py)：它在前台窗口用 `GetPixel` 连续读取 Inline 上按钮内一点的屏幕像素，记录每次变化的时间与值（输出在 `target/probe/number-box/motion/motion-trace.txt`，日志 `target/final/number-box-motion.log`）。`--reduced-motion` 下同一悬停 / 离开只有 255 → 243 与 243 → 255 两次采样跳变，没有中间值；四轮探针在 reduced 下也重跑了 `assert_core` 的几何、焦点顺序、点击、滚轮与浮层断言并通过。采样循环经 Python 读 GDI 像素，间隔约 1–12 ms 且随机器负载波动，所以只把约 83 ms 的持续段、逐级线性递变与“中途折返回到静止”作为判据，不把单个毫秒值当精确波形；只测了浅色 150 %，深色与高对比度只验证了稳定终态的配色（探针截图）。除步进按钮的填充外，没有其他动画层、计时器或补间。

## 交互与键盘

以下规则以 [`NumberBox.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/NumberBox/NumberBox.cpp) 的 `ValidateInput`、`StepValue`、`OnNumberBoxKeyDown`、`OnNumberBoxKeyUp`、`OnPointerWheelChanged` 与 `OnNumberBoxGotFocus` / `LostFocus` 为依据：

- 聚焦时全选文本（`select_text_on_focus`）。聚焦、失焦、点击字段或按 Tab 进入都走同一条路径。
- 提交（`ValidateInput`）：Enter、失焦，以及任何一次步进之前，都先解释当前文本。
  - 空文本（或只含空白）提交 `NaN`，即「没有值」。
  - `InvalidInputOverwritten`：无法解析或非有限的文本被丢弃，文本恢复为当前值的规范格式；越界的数字夹到最近的端点；可解析且未越界但与当前不同的数字作为提案发出；等于当前值的表达式也会被规范成数字文本（例如 `1 + 2` 显示 `3`）。提交改变文本时，光标移到末尾。
  - `Disabled`：可解析的有限数字原样发出（包括越界值），由 `change` 的调用方决定接不接受；无法解析的文本留在字段里，不发出提案，直到下一次有效提交。调用方不接受提案时，一帧后回到 `value` 的文本。
- `AcceptsExpression`：数字、`+` `-` `*` `/` `^` 与圆括号；只跳过 ASCII 空格。优先级 `^` 高于 `*` `/` 高于 `+` `-`，同级从左到右（所以 `2 ^ 3 ^ 2` 是 `64`）。前导负号属于数字本身（`-3^2` 是 `9`，`2*-3` 是 `-6`），没有其它一元运算符。括号不配对、未知字符、非有限结果都算非法。除以零产生 `NaN`，按空结果处理（清空字段、无值）。数字用 Rust 的 `f64` 解析（`1e3` 也接受）。
- 步进（`StepValue`）：先提交草稿得到基数；基数为 `NaN` 时不步进。否则加上 `small_change`（按钮、方向键、滚轮）或 `large_change`（`PageUp` / `PageDown`），再按当前 `wrap` 与 `validation_mode` 决定落点：
  - `wrap=true`：越过上界跳回下界，越过下界跳到上界（`10` 加一步得 `0`，`0` 减一步得 `10`），不是取模。
  - `wrap=false` 且 `InvalidInputOverwritten`：夹在端点。
  - `wrap=false` 且 `Disabled`：结果原样发出，不夹取。
- 按钮启用规则（`UpdateSpinButtonEnabled`）：当前值 `NaN` 时两枚按钮都禁用；`wrap=true` 或 `validation_mode=Disabled` 时只要字段可用，两枚按钮都可用；否则上按钮仅在值小于 `max` 时可用，下按钮仅在值大于 `min` 时可用。
- 键盘：`↑` 加 `small_change`，`↓` 减；`PageUp` 加 `large_change`，`PageDown` 减；按住会重复。Enter 提交并保持焦点；Escape 丢弃草稿文本、恢复当前值的文本，不提交、不关闭 Compact 浮层。其它键交给原生文本编辑器。Tab 按焦点顺序移到下一个可聚焦控件（跳过禁用字段），离焦时提交草稿。
- 滚轮：仅在字段有焦点且可用时，向上滚加 `small_change`、向下滚减。未聚焦时不拦截，留给父滚动容器。
- 步进按钮：鼠标按下与抬起之间若在按钮上，松手触发一次步进（与 NSH `on_press` 一致）。内联按钮压在字段右侧的命中层上，点击它不会把焦点从文本输入框移走（NSH 的输入框在按下时拒绝焦点转移）；`popup_pressed` 防止失焦抢先拆掉 Compact 浮层，按钮回调后焦点回到文本输入。步进按钮不是 Tab 停点，其角色是 `Button`，名称是 `Increase` / `Decrease`。
- Compact：字段有焦点时浮层出现；失去焦点、在浮层外按下、切换摆放方式、禁用时关闭。浮层里的 `Increase` / `Decrease` 与内联按钮行为相同。点击字段外会先关闭浮层并提交草稿。
- 禁用：字段不接收焦点（NSH 的输入框仍需 `readonly` 才不接收键盘），按钮 `IsEnabled=false`，文本、占位符、图标切到禁用色，滚轮与步进被忽略。程序化修改 `value` 仍然更新显示。
- 无障碍：字段是 `Spinner` 角色，名称为标题（空则占位符），提供 `RangeValue`（`Minimum`、`Maximum`、`Value`；`NaN` 时不报告）；`increment` / `decrement` 动作按 `small_change` 步进。步进按钮是名为 `Increase` / `Decrease` 的 `Button`。

## 已知偏差

- 解析与格式化使用 Rust `f64` 的不变区域文本：小数点是 `.`，没有千分位与区域设置（WinUI 通过 `DecimalFormatter` / `INumberParser` 跟随语言）。格式化取 10 位有效数字（模板里的 `SignificantDigitsNumberRounder` 也是 10），`-0` 显示 `0`。
- 不提供自定义 `NumberFormatter`；格式固定为上述 10 位有效数字 + 最短表示。
- 边界归一化：`min` / `max` 非有限时回退到默认端点，反序时取较低者为下界，而不是像 WinUI 的 `CoerceMinimum` / `CoerceMaximum` 那样把刚设置的端点写回另一端。这些归一化只影响显示与提案，不回写调用方。
- 不公开独立的 `Text` 属性；未提交文本只是内部草稿，`value` 从外部改变时草稿被丢弃（与 WinUI `Value` 改变走 `UpdateTextToValue` 的现象相同）。
- Compact 浮层画在宿主窗口内的 `overlay()` 上，而 WinUI 是独立 `Popup`：父元素裁剪时浮层可能被裁掉；贴近窗口边缘时由 NSH 选择换边或夹在安全区内（模板的 `-21` / `-27` 偏移不做逐像素复刻）。浮层背景用 `surface` 实色近似 WinUI 的 Acrylic 背景；阴影用 `theme_shadow(style, 16)`，高对比度下不加阴影。
- WinUI 的键盘处理里还有 Gamepad A / B 确认与取消；NSH 桌面没有手柄输入通道，本实现没有这两条映射。
- 与 Slider 相同，NSH 的 UIA `RangeValue` 把 `SmallChange` / `LargeChange` 按范围自动换算（0–100 时报告 5 与 20，0–10 时报告 0.5 与 2），不是本控件的 `small_change` / `large_change`；本控件自身的 `increment` / `decrement` 动作仍按 `small_change`。`SetValue` 的精确语义未在本次探针中作为通过条件。
- NSH 把描边画在字段填充之上；WinUI 的 `BackgroundSizing="InnerBorderEdge"` 让描边与页面底色合成。本实现对浅色文本框的两个渐变端点使用页面基准上预合成的值，上缘约为 229、底缘约为 134，深色仍使用原始白色 alpha。`CONTROL_EDGE`（禁用、聚焦非底边）仍是之前按页面底色预合成的实色近似。
- 浮层行高与校验提示等 WinUI 新版追加的可选模板部件（如有）没有包含；本实现对应快照 `144a053` 的 `DefaultNumberBoxStyle`。
- Windows 10 没有 Segoe Fluent Icons：WinUI 的 `SymbolThemeFontFamily` 在那里落到 Segoe MDL2 Assets，本实现不依赖它，改画内置 Fluent System Icons 同义 SVG（同一 DIP 盒、上下镜像；150% 下墨迹 13 × 8 px 内联、14 × 8 px 浮层、9–10 × 14 px 指示）。该回退只在本机把 DirectWrite 查询强制为缺字后的回退构建里量过，未在真实 Windows 10 或 macOS 上运行。

## 验证

[`smoke_number_box.py`](../../scripts/windows/smoke_number_box.py) 在真实窗口里覆盖（`--probe` 页有十个命名字段）：

- 几何：400 × 32 DIP 的字段（±2 px）；内联按钮 32 × 24 DIP、上边距 4、间隔 4、右距 4，且只出现在 Inline 字段；Compact 指示不单独成节点；浮层两枚按钮 36 × 36 DIP，纵向间隔 4 DIP，在字段下方、右边缘与字段右侧对齐（±12 DIP 容差内）。
- 状态：各字段的 UIA `Spinner` 值 / 范围（含空值没有范围、禁用 `IsEnabled=false`）、编辑框文本与标题读取值、步进按钮在两端与空值 / 禁用时的启用状态；浅色、深色、高对比度预览、减少动效四种外观全部重跑核心交互。
- 描边渐变：静止截图按 UIA 字段框逐像素读取四边与四角——浅色 / 减少动效端点按页面基准预合成为约 229 与 134，底边逐行变深且圆角处逐行收短；深色上 40、32、底 63、136、150；高对比度四边是等宽白线（255、128 / 128、255）且无补量；聚焦状态的两 DIP `focus_stroke` 底边同样按圆角逐行收短，禁用时没有渐变叠加（数值见[状态矩阵](#状态矩阵)）。
- 字形像素：150% DPI 的静止截图按 45 级亮度差取墨迹。每个 Inline 字段的两枚箭头为 15 × 8 px（浅色 / 减少动效）或 17 × 9 px（深色 / 高对比度），要求落在 9.4–12.2 × 4.6–6.8 DIP 的带宽内；逐行宽度（上按钮向下变宽 = 朝上，下按钮向下收窄 = 朝下）、上 / 下纵向镜像与按钮内居中（±2 px）同时断言。Compact 指示为 14 × 18 px、上下两个 V 形由 2–4 行空白隔开，中心距字段右缘 14 DIP（±2 px）且垂直居中。浮层按钮从屏幕合成截图 `capture(composed=True)` 读取（首次绘制前每 50 ms 重试，最多 2 s）：18 × 10 px（浅 / 深 / 减少动效）或 18 × 11 px（高对比度），同样检查朝向与镜像。若 `%WINDIR%\Fonts\SegoeIcons.ttf` 不存在，探针改用内置回退的墨迹带（内联 7.7–9.6 × 4.6–6.8 DIP、指示 5.0–7.8 × 8.0–11.0 DIP、浮层 8.0–11.0 × 4.3–7.5 DIP），与 `symbol_glyph` 是否走字体的依据一致。
- 内联与滚轮：未聚焦时滚轮不改变值；聚焦后方向键 / PageUp / PageDown、滚轮上下、两枚按钮点击各步进一次且焦点留在字段；打字只改草稿，Enter 提交、非法文本回退、Escape 恢复、失焦提交、越界夹取。
- 表达式：`2 + 3 * 4` → 14，`2 ^ 3 ^ 2` → 64，`(1 + 2) * 3` → 9，越界 `200` → 100，`1 +` 非法时保持原值且不回调，`10 / 0` → 清空且无范围。
- `ValidationMode=Disabled`：越界提案被调用方拒绝后文本与值回到原值；被接受后 `Increase` 再提越界值且按钮仍可用。
- 回绕：`wrap` 在两端向上 / 向下、PageUp / PageDown 都跳到另一端；空值：输入后恢复范围，清空后两枚按钮禁用、范围消失；步长：`small_change=0.5` 与 `large_change=25` 分别用于按钮 / 方向键与 PageUp / PageDown；无按钮字段：上下方向键与滚轮可用；被拒绝的字段：提案被拒绝后文本恢复且按钮仍可用；禁用：不取焦点、键入不改变文本和值。
- Compact：聚焦后浮层出现；点击浮层 `Increase` / `Decrease` 步进且焦点、草稿和浮层都保留；`↑` / `↓` 在浮层内仍然有效；Escape 恢复草稿但浮层不关；点其它字段后浮层关闭并提交；Tab 离开也关闭。

探针默认把浅 / 深 / 高对比度 / 减少动效四种用例的静止、浮层打开与结束截图 / UIA 快照写入 `target/probe/number-box/`，也可用 `--out` 指定目录，`--case light` 只跑一种。步进按钮底色的过渡由 [`smoke_number_box_motion.py`](../../scripts/windows/smoke_number_box_motion.py) 在同一窗口上逐像素采样：悬停进入 / 离开、按下 / 松开、中途折返与 `--reduced-motion` 的瞬切；时间序列与判据见[动画](#动画)，原始记录写在 `target/probe/number-box/motion/motion-trace.txt`。

探针同时用两种临时改动证明这些断言能抓住旧实现：`INLINE_GLYPH_SIZE` 改回 12 DIP 时浅色探针在 `Disabled inline: Increase arrow ink is 14x7 px (9.3x4.7 DIP), not the 9.4-12.2 DIP wide chevron expected` 失败；Compact 指示换回旧版 `arrow_bidirectional_up_down` 图形时在 `Compact indicator: ink is 7x14 px (4.7x9.3 DIP), not the 8.3-10.4 x 11.0-13.0 DIP glyph` 失败（日志 `target/final/number-box-regression-inline-12dip.log`、`number-box-regression-indicator-old.log`）。内置回退路径则用把 `symbol_font_coverage` 临时改为返回 `[false; 3]` 的构建量过：内联 13 × 8 px、指示 9 × 14 px（高对比度 10 × 14 px）、浮层 14 × 8 px（深色）；未在真实 Windows 10 或 macOS 运行。

Rust 侧 `cargo test -p fluent-nsh --lib number_box` 覆盖 17 项纯函数：WinUI 默认值、`NaN` 相等规则、边界归一化、夹取、10 位有效数字、普通数字解析、表达式优先级 / 负号 / 括号 / 非法输入 / 除以零 / 溢出、空文本与坏文本的提交、步进夹取、回绕、`Disabled` 不夹取、按钮启用条件与 UIA 范围换算为 `f32`。

## 用法

```rust
use fluent_nsh::controls::{
    NumberBoxSettings, NumberBoxValidationMode, fluent_number_box,
};
use nsh_core::prelude::*;

// 简单：0–100，步长 1，带标题与全选聚焦。
let value = signal(10.0);
view().w(px(200.0)).child(fluent_number_box(
    Some(SharedString::from("NumberBox")),
    value,
    NumberBoxSettings::new()
        .range(0.0, 100.0)
        .placeholder("Enter a number")
        .inline_spin_buttons(),
    move |next| value.set(next),
));

// 表达式：提交时求值，结果仍受范围约束。
let expression = signal(12.0);
fluent_number_box(
    Some(SharedString::from("Accepts expression")),
    expression,
    NumberBoxSettings::new()
        .range(0.0, 100.0)
        .accepts_expression(true)
        .inline_spin_buttons(),
    move |next| expression.set(next),
);

// 在回调里校验：拒绝的提案不会写回，字段回到当前值。
let validated = signal(50.0);
fluent_number_box(
    Some(SharedString::from("Validates in the change callback")),
    validated,
    NumberBoxSettings::new()
        .range(0.0, 100.0)
        .validation_mode(NumberBoxValidationMode::Disabled)
        .inline_spin_buttons(),
    move |next| {
        if (0.0..=100.0).contains(&next) {
            validated.set(next);
        }
    },
);

// Compact：聚焦时在字段下方弹出按钮；每次 0.5。
let compact = signal(25.0);
fluent_number_box(
    Some(SharedString::from("Compact")),
    compact,
    NumberBoxSettings::new().range(0.0, 100.0).small_change(0.5).compact_spin_buttons(),
    move |next| compact.set(next),
);

// 回绕：越过上界跳回下界。
let wrapped = signal(10.0);
fluent_number_box(
    Some(SharedString::from("Wraps")),
    wrapped,
    NumberBoxSettings::new().range(0.0, 10.0).large_change(5.0).wrap(true).inline_spin_buttons(),
    move |next| wrapped.set(next),
);

// 空值：NaN 显示为空，清空文本会再次提交 NaN。
let empty = signal(f64::NAN);
fluent_number_box(
    None,
    empty,
    NumberBoxSettings::new().range(0.0, 100.0).inline_spin_buttons(),
    move |next| empty.set(next),
);
```
