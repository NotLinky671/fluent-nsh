# Grid

行列布局面板。WinUI 里这是 `Microsoft.UI.Xaml.Controls.Grid`，本库对应 `fluent_grid`：一个用 `RowDefinitions` / `ColumnDefinitions` 定义星号、Auto 与固定像素轨道，用 `Grid.Row` / `Grid.Column` / `Grid.RowSpan` / `Grid.ColumnSpan` 放置子元素，并带 `RowSpacing`、`ColumnSpacing`、`Padding`、`BorderBrush`、`BorderThickness`、`CornerRadius` 与 `Background` 的面板。它继承 `Panel` 而不是 `Control`，没有模板、视觉状态、焦点或动画。

实现位于 [`src/controls/grid.rs`](../../src/controls/grid.rs)，独立样张是 [`showcase/src/bin/grid.rs`](../../showcase/src/bin/grid.rs)。

## 上游出处

| 项 | 依据 |
| --- | --- |
| 类语义、`RowDefinitions`、`ColumnDefinitions`、`ColumnSpacing` / `RowSpacing` 默认 `0` | [Grid 类](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.grid?view=windows-app-sdk-2.0) · [Grid.RowDefinitions](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.grid.rowdefinitions?view=windows-app-sdk-2.0) · [Grid.ColumnDefinitions](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.grid.columndefinitions?view=windows-app-sdk-2.0) |
| 附加属性 `Grid.Row` / `Grid.Column` 默认 `0`，`Grid.RowSpan` / `Grid.ColumnSpan` 默认 `1`；索引与跨度按有效轨道夹取 | [Grid.Row](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.grid.row?view=windows-app-sdk-2.0) · [Grid.Column](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.grid.column?view=windows-app-sdk-2.0) · [Grid.RowSpan](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.grid.rowspan?view=windows-app-sdk-2.0) · [Grid.ColumnSpan](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.grid.columnspan?view=windows-app-sdk-2.0) |
| `GridLength`（`Auto`、`*`、像素）与 `RowDefinition` / `ColumnDefinition` 默认 `1*` 及可选 `MinWidth` / `MaxWidth` / `MinHeight` / `MaxHeight` | [GridLength](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.gridlength?view=windows-app-sdk-2.0) · [GridUnitType](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.gridunittype?view=windows-app-sdk-2.0) · [RowDefinition](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.rowdefinition?view=windows-app-sdk-2.0) · [ColumnDefinition](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.columndefinition?view=windows-app-sdk-2.0) |
| 自身外观属性：`Padding`、`BorderBrush`（默认 `null`）、`BorderThickness`（默认 `0`）、`CornerRadius`（默认 `0`）、`Background`（默认 `null`）、`BackgroundSizing`（默认 `InnerBorderEdge`） | [Grid.Padding](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.grid.padding?view=windows-app-sdk-2.0) · [Grid.BorderBrush](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.grid.borderbrush?view=windows-app-sdk-2.0) · [Grid.BorderThickness](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.grid.borderthickness?view=windows-app-sdk-2.0) · [Grid.CornerRadius](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.grid.cornerradius?view=windows-app-sdk-2.0) · [Grid.BackgroundSizing](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.grid.backgroundsizing?view=windows-app-sdk-2.0) · [Panel.Background](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.panel.background?view=windows-app-sdk-2.0) |
| 无定义快捷键（所有子元素按内部可用尺寸测量并重叠在单格）、定义初始化（空集合等价单个 `1*`）、索引 / 跨度夹取、轨道测量与排列、间距与内外边距 | [官方 `Grid.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/core/core/elements/Grid.cpp) · [`GridDefinitions.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/core/core/elements/GridDefinitions.cpp) · [`GridLength.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/core/core/elements/GridLength.cpp) · [`Grid.h`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/core/inc/Grid.h) |
| 样例：240 × 160 Gray 3 × 3 Grid、50 DIP 轨道与四色 50 × 50 矩形、ColumnSpacing / RowSpacing 与 Red block `Grid.Column` / `Grid.Row` 滑块，以及 `Auto, Auto` 选项 Grid | [WinUI Gallery `GridPage.xaml`](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/Grid/GridPage.xaml) · [`GridPage.xaml.cs`](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/Grid/GridPage.xaml.cs) |

`IsWithoutRowAndColumnDefinitions()` 为真时跳过轨道算法：每个子元素按 `innerAvailableSize` 测量并取各轴最大值作为期望尺寸，排列时全部放进同一内部区域。否则空的行 / 列集合会补一个默认 `1*` 定义；`Pixel` 轨道使用固定长度，`Auto` 轨道由内容期望尺寸决定，`Star` 轨道在扣除固定与 Auto 轨道后按权重分配全部剩余空间（权重总和小于 `1` 时也按相对比例分完，例如 `0.25*` + `0.25*` 各得一半）。行 / 列索引夹到 `min(值, 有效轨道数 - 1)`，跨度夹到 `min(跨度, 有效轨道数 - 起始索引)`；组合间距为 `spacing × (轨道数 - 1)`，子元素排列矩形会累加所跨轨道的尺寸与内部间距。

## 入口与参数

```rust
fluent_grid(
    settings: GridSettings,
    children: impl FnOnce(GridBuilder) -> GridBuilder,
) -> impl Styled + Accessible
```

`children` 按声明顺序通过 `GridBuilder` 添加子元素。返回元素实现 `Accessible`（其父 trait 为 `Element`）与 `Styled`，可以继续设置 `.w(...)`、`.h(...)`、`.label(...)`、外边距或透明度。子元素需要实现 `Element + Styled`（本库控件和 NSH 视图链都满足）。

### `GridLength`

| 构造 | 含义 |
| --- | --- |
| `GridLength::auto()` | `GridLength.Auto`：`max-content` 内容轨道 |
| `GridLength::star(weight)` | `GridLength.Star(weight)`：按权重比例分完剩余空间，`0` 不占份额 |
| `GridLength::pixel(value)` | `GridLength.Pixel(value)`：固定 DIP 长度 |
| `GridLength::default()` | `GridLength::Star(1.0)`，对应 WinUI 定义的默认 `1*` |

负数、`NaN` 与 `±∞` 在生成轨道时归 `0`（WinUI 的 `GridLength` 校验会抛异常）；`Star(0.0)` 生成 `0fr`，不分配剩余空间，但星号轨道仍以内容最小尺寸为下限。正 `Star` 权重会先按同一轴上的正权重总和归一化（总和强制略大于 `1`，避免 CSS `fr` 在总和小于 `1` 时只占部分剩余空间），因此 `0.25*` + `0.25*` 等价于 `0.5fr + 0.5fr`，而 `0*` 仍保持 `0fr`。

### `GridSettings`

| 字段 | 类型 | 链式方法 | 默认 | 响应式 |
| --- | --- | --- | --- | --- |
| `row_definitions` | `Vec<GridLength>` | `row_definitions(..)` | 空（单个隐式 `1*` 行） | 否，构造时读取 |
| `column_definitions` | `Vec<GridLength>` | `column_definitions(..)` | 空（单个隐式 `1*` 列） | 否，构造时读取 |
| `row_spacing` | `Prop<f32>` | `row_spacing(..)` | `0`（DIP） | 是 |
| `column_spacing` | `Prop<f32>` | `column_spacing(..)` | `0`（DIP） | 是 |
| `padding` | `Prop<Edges<f32>>` | `padding(..)`、`padding_all(..)` | 四边 `0` | 是 |
| `border_brush` | `Option<Prop<AdaptiveColor>>` | `border_brush(..)` | `None`（`BorderBrush = null`，不绘制） | 是，随浅 / 深 / 高对比度自适应 |
| `border_thickness` | `Prop<Edges<f32>>` | `border_thickness(..)`、`border_thickness_all(..)` | 四边 `0` | 是 |
| `corner_radius` | `Prop<Corners<f32>>` | `corner_radius(..)`、`corner_radius_all(..)` | 四角 `0` | 是 |
| `background` | `Option<Prop<AdaptiveColor>>` | `background(..)` | `None`（`Background = null`，不绘制） | 是，随浅 / 深 / 高对比度自适应 |

`row_spacing` / `column_spacing` / `padding` / `border_thickness` / `corner_radius` 的非有限值与负值按 `0` 处理（NSH 的 gap、padding 与圆角不接受负值）。

### `GridBuilder`

| 方法 | 作用 |
| --- | --- |
| `new()` | 空的单格子元素列表（`fluent_grid` 会用实际有效轨道数创建 builder） |
| `child(element)` | 在行 `0`、列 `0` 添加子元素，跨度 `1 × 1`，`ZIndex` 为 `0` |
| `child_at(row, column, element)` | 在 `(row, column)` 添加子元素，跨度 `1 × 1`，`ZIndex` 为 `0` |
| `child_spanning(row, column, row_span, column_span, element)` | 在 `(row, column)` 添加跨越 `row_span × column_span` 的子元素，`ZIndex` 为 `0` |
| `child_with_z(row, column, row_span, column_span, z_index, element)` | 同时指定位置、跨度与 `ZIndex` |

- `row` / `column` 是 `impl Into<Prop<i32>>`，从 `0` 开始的零基索引，可响应式变化；超出有效轨道数时夹到最后一个有效行 / 列，负索引按 `0` 处理。
- `row_span` / `column_span` 是 `impl Into<Prop<i32>>`，可响应式变化；小于 `1` 按 `1` 处理，并夹到起始单元格之后剩余的有效轨道数。
- `z_index` 是 `impl Into<Prop<i32>>`，可响应式变化；超出 `±1,000,000` 的值夹到边界。相同值保持声明顺序，数值越大越先绘制、越早命中，负值落到默认 `0` 层后面。
- 每个子元素都会被放进一个单格（`1fr` / `1fr`）的内部裁剪容器，显式的 `col_start` / `col_end` / `row_start` / `row_end` 与 `z_index` 施加在这个容器（Grid 的直接网格项）上，不会交给 NSH 自动占位或把子元素拆到隐式轨道。请不要在同一个子元素上再声明 `.col_start()` / `.col_end()` / `.row_start()` / `.row_end()` / `.z_index()`；子元素自身的尺寸、对齐（如 `.self_center()`）、内外边距和样式仍由调用方决定。
- 子元素列表与轨道定义在构造时确定，不提供运行时增删子元素或修改定义的集合 API；需要改变时重建 Grid。位置、跨度、`ZIndex`、间距、内外边距、描边、圆角与背景可以只改信号。

```rust
use fluent_nsh::controls::{GridLength, GridSettings, fluent_grid};

let panel = fluent_grid(
    GridSettings::new()
        .column_definitions([GridLength::auto(), GridLength::star(1.0)])
        .row_definitions([GridLength::auto(), GridLength::star(1.0)])
        .column_spacing(8.0_f32)
        .row_spacing(8.0_f32)
        .padding_all(12.0_f32)
        .background(AdaptiveColor::rgb(0xFFFFFF, 0x202020)),
    |grid| {
        grid.child_at(0_i32, 0_i32, label)
            .child_at(0_i32, 1_i32, editor)
            .child_spanning(1_i32, 0_i32, 1_i32, 2_i32, footer)
    },
)
.w(px(360.0));
```

## 布局与渲染语义

- **轨道映射**：`Pixel(v)` 写成 `<v>px`，`Star(w)` 按同轴正权重归一化后写成 `fr`（见 [`GridLength`](#gridlength)），`Auto` 写成 `max-content`（由内容决定轨道尺寸，和 WinUI 的 `Auto` 一样不会把内容压成换行宽度）。`0.25*` + `0.25*` 在 400 DIP 宽 Grid 中各得 200 DIP，而不是 CSS 原始 `fr` 的一半空间。某一轴的定义为空时该轴生成单条 `1fr`（对应 WinUI 空集合默认的单个 `1*` 定义）；两轴定义都为空时同样生成 `1fr` / `1fr` 单格，所有子元素显式放在该格内并重叠，Grid 期望尺寸为各子元素期望尺寸的逐轴最大值。
- **固定轨道与空 Grid**：NSH 只根据网格项计算 Grid 的固有尺寸，因此没有子元素时会报告 `0 × 0`。当设置了定义但子元素列表为空时，本库放入一个 `0 × 0` 的不可见内部项（`visibility: hidden`，仍参与布局，不绘制也不命中），让 NSH 建立全部轨道。这样固定像素轨道与组合间距会像 WinUI 一样进入期望尺寸（例如 `50px 50px`、列距 `10`、`20px 30px`、行距 `5` 的期望尺寸为 `110 × 55`），而纯 `Star` / `Auto` 无内容轨道仍为 `0 × 0`。两轴定义都为空且无子元素时保持 `0 × 0`，不添加内部项。
- **间距与跨度**：`ColumnSpacing` / `RowSpacing` 只加在相邻轨道之间；跨多轨的子元素尺寸累加所跨轨道与它们之间的间距（三列 `50px` 加 `8` 间距的跨三列单元格宽 `166`）。间距也计入 Grid 期望尺寸（`spacing × (轨道数 - 1)`）。
- **内边距与描边**：`Padding` 与 `BorderThickness` 共同决定内部区域；子元素单元格从 `padding + border` 的内侧开始，可用宽高减去两侧之和。`border_brush` 为 `None` 时使用透明描边色，但 `border_thickness` 仍然占据布局空间（与 WinUI `BorderBrush = null` 相同）。`background` / `border_brush` 是 `AdaptiveColor`，跟随浅色、深色与高对比度外观解析。
- **圆角与裁剪**：`corner_radius` 设置 Grid 根视图的背景 / 描边圆角。裁剪分两层：每个子元素被包在一个单格（`1fr` / `1fr`）`overflow: hidden` 容器里，容器尺寸就是该子元素所占单元格的尺寸，因此子元素大于自身单元格（例如 50 DIP 列里的 80 DIP 宽子元素）时仍按原尺寸排列，但绘制被裁到单元格边界；Grid 根视图也设置 `overflow: hidden`，把轨道 / 间距总尺寸超出 Grid 边界（例如 Gallery 240 × 160 Grid 在 `RowSpacing = 16` 时三行共需 182 DIP，第 3 行仍排列在 `y = 132`、高 50，但绘制被裁到 `y = 160`）或子元素超出单元格并进一步超出 Grid 的内容裁到 Grid 布局框。官方依据：WinUI `Grid::ArrangeOverride` 仍把子元素排列到计算出的单元格矩形；`FrameworkElement::ArrangeCore` / `UpdateLayoutClip` 在期望尺寸超过布局槽或子元素超过单元格槽时施加矩形布局裁剪；NSH CSS grid 默认不裁剪越界网格项，因此本库显式使用单元格容器与根视图裁剪。裁剪为矩形，不随 `corner_radius` 圆角变化。
- **星号轨道与溢出**：星号轨道按归一化后的权重比例分配扣除固定与 Auto 轨道后的全部剩余空间；权重为 `0` 不占份额。星号轨道仍受内容最小尺寸约束，内容大于单元格时保留排列尺寸，由单元格容器裁到单元格边界，再由 Grid 根视图裁到 Grid 边界（与 WinUI 星号轨道按内容最小值扩张后由布局槽裁剪一致）。
- **Auto 轨道与长文本**：`max-content` 以内容自然尺寸为轨道宽度；`TextWrapping::Wrap` 文本放在 Grid 自动宽度上下文中时保持自然单行宽度，不会被 Grid 压窄。Auto 与 Star 混合、多跨度循环依赖的复杂测量由 NSH / CSS grid 完成，可能与 WinUI `MeasureOverride` 的四组单元格顺序存在细微差异，见[已知偏差](#已知偏差)。
- **RTL**：父容器 `LayoutDirection::Rtl` 下，列按从右到左顺序排列（逻辑第 0 列在最右侧），子元素放置索引仍是逻辑列号；行始终从上到下。
- **背景与边框绘制**：`background` 为空时不绘制填充；设置了 `border_brush` 时边框颜色同时应用到四边，`border_brush` 为空时四边透明。`corner_radius` 同时作用于背景和四条边框。
- **嵌套**：Grid 可以作为另一个 Grid 的子元素；内部 Grid 在其单元格内获得自己的可用尺寸，子元素坐标相对于内部 Grid。子元素经单元格容器包裹，NSH 挂载帧的相对直接父视图是该容器；排障时子元素位置等于容器位置加子元素自身位置。

## 无障碍

Grid 是布局面板，本身不提供 UIA 角色、焦点、键盘操作或 Tab 停靠点；子元素保留各自的无障碍语义、焦点顺序与交互。返回元素实现 `Accessible`，调用方可用 `.label(...)` 给整个面板命名，也可给子元素设置标签。每个子元素外层的单格裁剪容器没有标签，但逻辑 / 无障碍树中每个子元素多一层内部 `view` 节点；空 Grid 的内部 `0 × 0` 不可见项同样没有标签，逻辑 / 无障碍树多一个内部节点；原生 UIA 树未在真实窗口中核验，见[已知偏差](#已知偏差)与[验证](#验证)。

## 动效

**Grid 没有官方动效。** 它是 `Panel` 而非 `Control`，没有 `ControlTemplate`、`VisualStateGroup`、`Storyboard`、`ThemeTransition`、`AnimatedIcon` 或 Composition 关键帧。上游 [`Grid.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/core/core/elements/Grid.cpp)、[`GridDefinitions.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/core/core/elements/GridDefinitions.cpp)、[`GridLength.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/core/core/elements/GridLength.cpp)、`Grid.h`、`Grid.g.cpp` 中没有 `Storyboard` / `Transition` / `Animation` / `VisualState` / `Composition` 引用；官方 Gallery 样例 `GridPage.xaml` / `GridPage.xaml.cs` 也没有过渡，滑块通过 `{x:Bind}` 直接改 `ColumnSpacing`、`RowSpacing`、`Grid.Column` 与 `Grid.Row`。

本库不添加淡入、移动补间或隐式过渡。`row_spacing` / `column_spacing`、`padding`、`border_thickness`、`corner_radius`、`background` / `border_brush`、子元素位置 / 跨度 / `ZIndex` 以及外观变化在下一次提交直接落到新布局、新样式、新顺序或新颜色；减少动效开关不会改变行为，因为本来就没有动画分支。无窗口测试在首次挂载与响应式更新（含按钮按压触发的多信号变化与外观切换）后检查 `MountBatch`，断言没有 `LayoutAnimation`、`Animation` 或 `AnimationBindings` 项。

按用户不启动窗口、不占用鼠标的要求，本轮没有在原生窗口上逐帧采样 Grid 变化；验证方式与未验证项见[验证记录](../validation-windows.md#grid)。

## 已知偏差

- **每定义 Min / Max 未实现**：WinUI `RowDefinition` / `ColumnDefinition` 的 `MinHeight` / `MaxHeight` / `MinWidth` / `MaxWidth` 与 `GridLength` 在同一对象上；本库的轨道仅由 `GridLength` 表示，不支持逐轨道最小 / 最大约束，星号轨道的内容最小尺寸仍由 CSS grid 自动处理。
- **`BackgroundSizing` 未实现**：WinUI 默认 `InnerBorderEdge`，背景停在描边内侧；NSH 只支持 `border-box` 背景裁剪，本库背景绘制在描边下方（`OuterBorderEdge` 行为）。描边不透明时外观一致；描边半透明或透明时会看到背景延伸到描边区域。
- **裁剪范围与时机**：WinUI 只在期望尺寸超过布局槽、或子元素期望尺寸超过其单元格时施加布局裁剪（例如负外边距或变换故意越出 Grid 的内容可能保留）；本库为每个子元素固定添加一个单格 `overflow: hidden` 容器，并把 Grid 根视图也设为 `overflow: hidden`，因此始终把子元素裁到单元格边界、把内容裁到 Grid 边界。正常固定 / 星号 / Auto 轨道与跨单元格内容的外观与 WinUI 一致，但负外边距、变换或故意越过单元格 / Grid 的内容也会被裁掉。裁剪为矩形，不随 `corner_radius` 变化；WinUI 布局裁剪同样是布局槽矩形，圆角内容裁剪若有差异未在原生窗口核验。
- **子元素包裹容器**：每个子元素外多一层无标签的单格 Grid 容器（负责行列线、`ZIndex` 与单元格裁剪），逻辑 / 无障碍树节点数按子元素数增加，子元素的 NSH 挂载帧相对该容器；容器内部的单格轨道默认拉伸自动尺寸子元素。
- **定尺寸子元素的对齐**：WinUI 默认 `HorizontalAlignment` / `VerticalAlignment` 为 `Stretch`，当子元素显式设置 `Width` / `Height` 小于单元格时会在单元格中居中，超出时退回起点；NSH CSS grid 对显式尺寸子元素对齐到起点（RTL 下水平方向按 CSS 逻辑起点）。需要其他位置时请给子元素设置 `.self_center()` / `.self_start()` / `.self_end()` 等；自动尺寸子元素两边都会拉伸填满单元格。
- **负索引与非法值归一**：负的 `Grid.Row` / `Grid.Column` 本库按 `0` 处理；负跨度按 `1`；负数、`NaN`、`±∞` 的 `GridLength` 与间距 / 内边距 / 描边 / 圆角长度按 `0` 处理，不抛异常。
- **定义与子元素列表不可变**：`row_definitions` / `column_definitions` 与子元素列表在构造时读取，不能运行时增删改集合；需要重建元素。间距、内边距、描边、圆角、背景以及子元素的位置 / 跨度 / `ZIndex` 是响应式的。
- **空 Grid 内部项**：设置了定义但无子元素时，Grid 根视图下多一个不可见的 `0 × 0` 网格项，用于让 NSH 计算固定轨道与间距的期望尺寸。它不绘制、不命中，但没有子元素的公开 Grid 在 NSH 树中逻辑节点数多一个。
- **Auto / Star 复杂测量顺序**：WinUI 在 `MeasureOverride` 中按单元格类型分四组依次测量以打破 Auto 与 Star 的循环依赖；NSH 使用 CSS grid 的固有尺寸与轨道解析算法。单轴 Auto、Star 权重、跨度和间距等常规场景已在单测覆盖，但多轴 Auto + Star 互相跨越多单元格的循环依赖未逐例对照 WinUI。
- **布局取整**：NSH 将布局结果取整到整点（DIP），星号比例分配可能出现整点取整；WinUI 在默认 `UseLayoutRounding` 下按设备像素取整，高 DPI 下位置可能有 1 像素以内的差异。
- **原生层未核验**：按用户要求未启动原生窗口或探针，因此未在原生 UIA 树、DPI / 文本缩放、真实高对比度或减少动效、触摸、RTL 系统、窄窗口与 macOS 上复验 Grid、空 Grid 内部项和越界子元素；这些项目仍是待验证项。

## 验证

无窗口单测位于 [`src/controls/grid.rs`](../../src/controls/grid.rs) 的 `tests` 模块，运行：

```sh
cargo test -p fluent-nsh --lib grid::tests:: --locked
```

十八项测试覆盖：

1. `settings_defaults_and_length_sanitization_follow_winui`：全部默认值；`GridLength` 默认 `1*`；像素 / 星号 / Auto 模板；负值与非有限值的清理；索引与跨度夹取；`ZIndex` 夹到 `±1,000,000`；所有链式设置方法。
2. `gallery_pixel_grid_places_cells_with_spacing`：Gallery 240 × 160 3 × 3 像素网格、8 DIP 间距下四色块位置，Gray 背景，Grid 边界裁剪，无动画项。
3. `fixed_tracks_and_spacing_beyond_the_grid_are_clipped_at_the_grid_bounds`：三行 `50px` + 行距 `16`（共 `182`）放进 `160` 高 Grid 时第 3 行仍排列在 `y = 132`、高 `50`，Grid 设置边界裁剪（对应 Gallery 样例拖动滑块时红块超出 Gray 背景的回归）。
4. `spans_add_gaps_between_the_tracks_they_cover`：跨三列（`166` 宽）与跨三行（`166` 高）子元素累加间距。
5. `star_tracks_distribute_space_by_weight_and_span_the_gap_area`：`1* / 2* / 50px` 在 300 DIP 宽中的 `83.33 / 166.67 / 50` 分配与跨两列星号宽度 `250`。
6. `auto_tracks_size_to_content_and_star_tracks_take_the_rest`：Auto 列 `80`、Auto 行 `30`，星号列 `220`、星号行 `70`；Auto 列中的长换行文本以自然单行宽度测量。
7. `empty_grid_reports_fixed_track_and_spacing_size_but_star_tracks_size_to_zero`：无子元素固定轨道 Grid 期望 `110 × 55`，仅列时 `110 × 0`，纯星号 / Auto 与无定义空 Grid 为 `0 × 0`。
8. `empty_definitions_shortcut_overlaps_children_and_sizes_to_the_largest`：无定义捷径按逐轴最大子元素期望 `100 × 80` 定尺寸，两个子元素重叠在同一单元格；空无定义 Grid 为 `0 × 0`。
9. `padding_border_background_and_corner_radius_apply_around_the_grid`：10 DIP 内边距 + 1 DIP 描边后的内部单元格位置与尺寸、四角圆角、描边宽度 / 颜色、浅色与深色自适应背景，Grid 边界裁剪。
10. `null_border_brush_paints_nothing_but_still_reserves_layout_space`：无 `border_brush` 时描边透明但仍占 3 DIP 布局空间。
11. `out_of_range_placement_clamps_to_the_effective_tracks`：负索引归 `0`、越界索引夹到末行 / 末列、跨度夹到剩余轨道、`5 × 5` 跨满全 Grid，以及 `ZIndex` 排序（负值居后、同值保持声明顺序、高值在前）。
12. `reactive_placement_and_z_index_update_without_animation`：按压按钮后子元素位置与 `ZIndex` 响应式更新，层叠顺序改变，全程无动画项。
13. `reactive_spacing_padding_border_corner_and_background_update_without_animation`：按压按钮后列距 / 行距、内边距、描边、圆角与自适应背景同时更新，切换深色外观后背景与描边颜色跟随，全程无动画项。
14. `rtl_layout_mirrors_columns`：RTL 下 `30px / 70px` 两列从右向左镜像到 `270` 与 `200`。
15. `a_missing_axis_is_one_implicit_star_track_and_zero_star_takes_no_share`：仅定义行时隐式列 `1*` 填满宽度、仅定义列时隐式行 `1*` 填满高度；`0*` 轨道不占份额。
16. `nested_grid_lays_out_in_its_cell_and_outer_overflow_is_clipped`：嵌套 Grid 在单元格内按 `140 × 50` 排布并计算内列距；星号轨道被 200 DIP 子元素撑出 100 DIP Grid 边界时保留排列尺寸并裁剪到 Grid 边界。
17. `star_weights_below_one_fill_the_available_space_like_winui`：`0.25* / 50px / 0.25*` 在 300 DIP 宽中把扣除固定列后的 250 DIP 按 125 / 125 分完，两个 `0.25*` 行在 200 DIP 高中各得 100 DIP，验证权重总和小于 `1` 时与 WinUI 一致。
18. `children_larger_than_their_cells_are_clipped_to_the_cell_bounds`：80 × 20 子元素放在 50 × 20 单元格、50 × 40 子元素放在 50 × 20 单元格时保留排列尺寸，但各自无标签单元格容器为单元格尺寸且设置 `overflow_hidden`，验证单元格级裁剪。

样张 [`showcase/src/bin/grid.rs`](../../showcase/src/bin/grid.rs) 复刻 Gallery Grid 样例（3 × 3 样本、四色块与四个滑块，选项区本身使用 `Auto, Auto` Grid）并通过 `cargo build -p fluent-nsh-showcase --bin grid --locked` 编译；按用户要求未运行原生窗口。完整命令结果与未验证项见 [Windows 验证记录](../validation-windows.md#grid)。

## 相关

- [Canvas](canvas.md)：绝对定位的 Panel，同为无模板、无动画的布局面板。
- [TextBlock](text-block.md)：常作为 Grid 子元素的只读文本；Grid 的 Auto 轨道不会压窄其自然宽度。
- [WinUI 样式规范](../winui-style-guide.md)：控件几何与基准。
