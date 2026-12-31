# VariableSizedWrapGrid

可变尺寸换行面板。WinUI 里这是 `Microsoft.UI.Xaml.Controls.VariableSizedWrapGrid`，本库对应 `fluent_variable_sized_wrap_grid`：把子元素放进固定尺寸的瓦片（`ItemWidth` / `ItemHeight`），按 `Orientation` 沿纵向（默认）或横向逐行填满稀疏占用图，子元素可用附加属性 `VariableSizedWrapGrid.RowSpan` / `VariableSizedWrapGrid.ColumnSpan` 跨越多行多列。它继承 `Panel` 而不是 `Control`，没有模板、视觉状态、焦点、键盘处理或动画；自身唯一的外观属性是 `Panel.Background`（默认 `null`）。

实现位于 [`src/controls/variable_sized_wrap_grid.rs`](../../src/controls/variable_sized_wrap_grid.rs)，独立样张是 [`showcase/src/bin/variable_sized_wrap_grid.rs`](../../showcase/src/bin/variable_sized_wrap_grid.rs)，原生探针是 [`scripts/windows/smoke_variable_sized_wrap_grid.py`](../../scripts/windows/smoke_variable_sized_wrap_grid.py)。

## 上游出处

| 项 | 依据 |
| --- | --- |
| 类语义、`Orientation`（默认 `Vertical`）、`ItemWidth` / `ItemHeight`（默认 `NaN`，取第一个子元素的期望尺寸）、`MaximumRowsOrColumns`（默认 `-1`，仅大于 0 时限行） | [VariableSizedWrapGrid 类](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.variablesizedwrapgrid?view=windows-app-sdk-2.0) · [VariableSizedWrapGrid.Orientation](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.variablesizedwrapgrid.orientation?view=windows-app-sdk-2.0) · [VariableSizedWrapGrid.ItemWidth](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.variablesizedwrapgrid.itemwidth?view=windows-app-sdk-2.0) · [VariableSizedWrapGrid.ItemHeight](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.variablesizedwrapgrid.itemheight?view=windows-app-sdk-2.0) · [VariableSizedWrapGrid.MaximumRowsOrColumns](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.variablesizedwrapgrid.maximumrowsorcolumns?view=windows-app-sdk-2.0) · [Orientation](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.orientation?view=windows-app-sdk-2.0) |
| `HorizontalChildrenAlignment`（默认 `Left`）与 `VerticalChildrenAlignment`（默认 `Top`），均支持 `Center` / `Right|Bottom` / `Stretch` | [VariableSizedWrapGrid.HorizontalChildrenAlignment](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.variablesizedwrapgrid.horizontalchildrenalignment?view=windows-app-sdk-2.0) · [VariableSizedWrapGrid.VerticalChildrenAlignment](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.variablesizedwrapgrid.verticalchildrenalignment?view=windows-app-sdk-2.0) · [HorizontalChildrenAlignment](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.horizontalchildrenalignment?view=windows-app-sdk-2.0) · [VerticalChildrenAlignment](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.verticalchildrenalignment?view=windows-app-sdk-2.0) |
| 附加属性 `VariableSizedWrapGrid.RowSpan` / `VariableSizedWrapGrid.ColumnSpan`（默认 `1`，不大于 0 的值视为 `1`） | [VariableSizedWrapGrid.RowSpan](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.variablesizedwrapgrid.rowspan?view=windows-app-sdk-2.0) · [VariableSizedWrapGrid.ColumnSpan](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.variablesizedwrapgrid.columnspan?view=windows-app-sdk-2.0) · [VariableSizedWrapGrid.GetRowSpan](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.variablesizedwrapgrid.getrowspan?view=windows-app-sdk-2.0) · [VariableSizedWrapGrid.GetColumnSpan](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.variablesizedwrapgrid.getcolumnspan?view=windows-app-sdk-2.0) |
| `Panel.Background`（默认 `null`） | [Panel.Background](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.panel.background?view=windows-app-sdk-2.0) |
| 测量 / 排列、占用图、对齐偏移与期望尺寸公式 | [官方 `VariableSizedWrapGrid_Partial.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/dxaml/lib/VariableSizedWrapGrid_Partial.cpp) · [`VariableSizedWrapGrid_Partial.h`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/dxaml/lib/VariableSizedWrapGrid_Partial.h) · [`VariableSizedWrapGrid_OccupancyMap.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/dxaml/lib/VariableSizedWrapGrid_OccupancyMap.cpp) · [`WrapGrid_Partial.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/dxaml/lib/WrapGrid_Partial.cpp) · [`OrientedSize.h`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/dxaml/lib/OrientedSize.h) |
| 行列跨度与 8 个 100 × 100 子元素的包装位置 | [`VariableSizedWrapGridIntegrationTests.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/test/native/external/controls/variablesizedwrapgrid/VariableSizedWrapGridIntegrationTests.cpp) 的 `CanChangeRowAndColumnSpans` 等 |
| 样例：400 DIP 宽、44 DIP 瓦片、`MaximumRowsOrColumns = 3` 的红 / 蓝（行跨 2，高 80）/ 绿（列跨 2，宽 80）/ 黄（2 × 2，80 × 80）矩形，`Horizontal` / `Vertical` Orientation 单选组（默认 `Vertical`） | [WinUI Gallery `VariableSizedWrapGridPage.xaml`](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/VariableSizedWrapGrid/VariableSizedWrapGridPage.xaml) · [`VariableSizedWrapGridPage.xaml.cs`](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/VariableSizedWrapGrid/VariableSizedWrapGridPage.xaml.cs) |

`VariableSizedWrapGrid` 的 `MeasureOverride` / `ArrangeOverride`（父类 `WrapGrid` 与自身 `Partial.cpp`）先用 `ItemWidth` / `ItemHeight`（未设置时取第一个子元素的期望尺寸）作为瓦片尺寸，按 `Orientation` 与 `MaximumRowsOrColumns` 算出每行瓦片数 `items_per_line` 与间接轴瓦片数上限 `max_col`，再用 `OccupancyMap` 从 `(0, 0)` 起逐个子元素扫描并占据一个完整矩形：`Orientation.Horizontal` 时扫描时交换行列跨度，成功占据的条目不收缩跨度，`Vertical` 时按行向下填、满列换列，`Horizontal` 时按列向右填、满行换行。排列阶段用占用图里实际跨度的边界求每个子元素矩形，复现官方“位于首行 / 首列的跨线瓦片不强制收缩到行内”的 `force-clip avoidance`，加 `ComputeHorizontalAndVerticalAlignment` 的行起始偏移与 `Stretch` 行间距，以及 `ComputeAlignmentOffset` 的子元素居中偏移；期望尺寸是直接轴 `item * items_per_line + justification * (items_per_line + 1) + start * 2`、间接轴 `item * line_count + justification * (line_count + 1) + start * 2`，非有限值按 WinUI `FrameworkElement` 的 `NaN` 归零规则落到 `0`。

## 入口与参数

```rust
fluent_variable_sized_wrap_grid(
    settings: VariableSizedWrapGridSettings,
    children: impl FnOnce(VariableSizedWrapGridBuilder) -> VariableSizedWrapGridBuilder,
) -> impl Styled + Accessible
```

`children` 按声明顺序通过 `VariableSizedWrapGridBuilder` 添加子元素。返回元素实现 `Accessible`（其父 trait 为 `Element`）与 `Styled`，可以继续设置 `.w(...)`、`.h(...)`、`.label(...)`、透明度或 `background(...)`。子元素需要实现 `Element + Styled`（本库控件和 NSH 视图链都满足）。

### `VariableSizedWrapGridOrientation`

| 值 | 含义 |
| --- | --- |
| `VariableSizedWrapGridOrientation::Vertical` | 默认；子元素从上到下填满一列，满后换到下一列 |
| `VariableSizedWrapGridOrientation::Horizontal` | 子元素从起点到终点填满一行，满后换到下一行 |

### `HorizontalChildrenAlignment` / `VerticalChildrenAlignment`

| 类型 | 值 | 含义 |
| --- | --- | --- |
| `HorizontalChildrenAlignment` | `Left`（默认）、`Center`、`Right`、`Stretch` | 整组网格线在可用宽度内的起始偏移与额外宽度分配 |
| `VerticalChildrenAlignment` | `Top`（默认）、`Center`、`Bottom`、`Stretch` | 整组网格线在可用高度内的起始偏移与额外高度分配 |

### `VariableSizedWrapGridSettings`

| 字段 | 类型 | 链式方法 | 默认 | 响应式 |
| --- | --- | --- | --- | --- |
| `orientation` | `Prop<VariableSizedWrapGridOrientation>` | `orientation(..)`、`horizontal()`、`vertical()` | `Vertical` | 是 |
| `item_width` | `Prop<f32>` | `item_width(..)` | `NaN`（取第一个子元素期望宽度） | 是 |
| `item_height` | `Prop<f32>` | `item_height(..)` | `NaN`（取第一个子元素期望高度） | 是 |
| `horizontal_children_alignment` | `Prop<HorizontalChildrenAlignment>` | `horizontal_children_alignment(..)` | `Left` | 是 |
| `vertical_children_alignment` | `Prop<VerticalChildrenAlignment>` | `vertical_children_alignment(..)` | `Top` | 是 |
| `maximum_rows_or_columns` | `Prop<i32>` | `maximum_rows_or_columns(..)` | `-1`（不限） | 是 |
| `background` | `Option<Prop<AdaptiveColor>>` | `background(..)` | `None`（`Background = null`，不绘制） | 是，随浅 / 深 / 高对比度自适应 |

- `item_width` / `item_height` 为 `NaN` 表示自动，取第一个子元素在对应轴上的期望尺寸；有限负值归 `0`；`±∞` 与 `NaN` 相同按自动处理。
- `maximum_rows_or_columns` 只有大于 `0` 时才限制每行瓦片数（`0` 与负数都不限行），与 WinUI 一致。
- `background` 是 `AdaptiveColor`，跟随浅色、深色与高对比度外观解析；默认不绘制（透明）。

### `VariableSizedWrapGridBuilder`

| 方法 | 作用 |
| --- | --- |
| `new()` | 空的子元素列表 |
| `child(element)` | 按声明顺序追加一个 `1 × 1` 子元素 |
| `child_with_spans(row_span, column_span, element)` | 追加一个带 `VariableSizedWrapGrid.RowSpan` / `ColumnSpan` 的子元素；两者都接受 `impl Into<Prop<i32>>`，可响应式 |

- 跨度不大于 `0` 的值按 `1` 处理（同 `GetRowAndColumnSpan`）；大于 `1024` 的值夹到 `1024`，避免稀疏占用图在病态输入下无界遍历。
- 子元素列表在构造时确定，不提供运行时增删子元素的集合 API；需要改变列表时重建面板。`orientation`、`item_width` / `item_height`、对齐、`maximum_rows_or_columns`、`background` 与每个子元素的跨度都可以只改信号。

```rust
use fluent_nsh::controls::{VariableSizedWrapGridSettings, fluent_variable_sized_wrap_grid};

let panel = fluent_variable_sized_wrap_grid(
    VariableSizedWrapGridSettings::new()
        .vertical()
        .item_width(44.0_f32)
        .item_height(44.0_f32)
        .maximum_rows_or_columns(3_i32),
    |grid| {
        grid.child(red)
            .child_with_spans(2_i32, 1_i32, blue)
            .child_with_spans(1_i32, 2_i32, green)
            .child_with_spans(2_i32, 2_i32, yellow)
    },
)
.w(px(400.0));
```

## 布局与渲染语义

- **实现方式**：NSH 的布局基于 CSS/Taffy，不暴露 `MeasureOverride` / `ArrangeOverride`。面板根视图放一个隐藏但参与布局的 sizer（由信号驱动的宽高）报告 WinUI 公式算出的期望尺寸：未受约束轴取当前布局结果，受约束轴取去掉该轴约束后的自然期望尺寸，使外部约束放宽时自动尺寸面板能长回自然尺寸并重新换行。子元素各放进一个绝对定位、裁剪到瓦片的单格 `1fr × 1fr` 网格单元格；根视图与每个子元素的帧通过 `watch_measure` 读取，一个 `effect` 调用纯布局函数算出瓦片矩形、行对齐与子元素居中偏移，只把发生变化的信号写回 `cell_left` / `cell_top` / 单元格宽高 / 偏移。期望尺寸、占用图扫描、行 / 列 `Span`、`MaximumRowsOrColumns` 限行与 `force-clip avoidance` 都是纯 Rust，直接用上游样例的数值断言。
- **自动瓦片尺寸**：`ItemWidth` / `ItemHeight` 为 `NaN` 时分别取第一个子元素观察到的期望宽度 / 高度（除以跨度与行数）。首个单元格的两个自动轴用 `Width: max-content` / `Height: auto` 并按当前可用尺寸写入 `MaxWidth` / `MaxHeight`，其他轴用 `px`；后续子元素的自动轴使用已求出的瓦片尺寸。
- **尺寸约束检测**：根 `watch_measure` 把观察到的根槽尺寸与上一轮 sizer 实际写入的值比较，差值超过 `1.0` DIP 就把该轴记为受约束并保持到面板重建；受约束轴以观察到的根尺寸为可用空间，否则为无界（与 WinUI 自动尺寸面板收到 `∞` 或父级拉伸槽一致）。受约束轴上 sizer 报告去掉该轴约束后的自然期望尺寸（另一轴保留当前可用空间），排列仍使用当前根槽，因此外部约束放宽时（例如 `.max_w` 从 `200` 改为 `400`），自动尺寸面板的根槽随内容从 `200` 长到 `400`，`watch_measure` 触发 `effect` 重算并重新换行，不会停在旧约束尺寸。若父容器给自动尺寸面板一个更大的拉伸槽，根仍然按槽宽排列（`HorizontalAlignment = Stretch` 的 WinUI 表现）。
- **对齐**：`HorizontalChildrenAlignment` / `VerticalChildrenAlignment` 按 `ComputeAlignmentOffsets` 计算整组网格线的起始偏移与 `Stretch` 间距：`Center` 为 `max((available - required) / 2, 0)`，`Right` / `Bottom` 为 `max(available - required, 0)`，`Stretch` 把 `/ (totalLines + 1)` 的间距加到每行/列之间；无界可用空间或 `NaN` 期望尺寸时偏移为 `(0, 0)`。默认的整组 `Left` / `Top` 在纵向时让 2 个 100 × 100 子元素位于 `(0, 0)` 与 `(0, 100)`，居中时为 `(150, 50)` 与 `(150, 150)`，右 / 下时为 `(300, 100)` 与 `(300, 200)`。
- **子元素对齐**：WinUI 子元素默认 `Stretch`：显式尺寸小于瓦片子元素在瓦片内居中（Gallery 的 80 高蓝色在 88 高槽中 `y = 4`、80 宽绿色在 88 宽槽中 `x = 4`、80 × 80 黄色在 88 × 88 槽中 `(4, 4)`），显式尺寸更大的子元素停在瓦片左上并被瓦片与面板裁剪。无显式尺寸的子元素被 `1fr × 1fr` 单元格拉伸填满瓦片（Gallery 的红色为 44 × 44）。子元素自身设置的 `.self_center()` / `.self_end()` 会被保留；显式尺寸与瓦片尺寸相等时偏移为 `0`。
- **隐藏与未排列子元素**：`.hidden()` 使用 NSH 的 `visibility: hidden`（仍参与布局），与 WinUI 的占用图一致——隐藏子元素仍占一个瓦片，后续子元素位置不变。无法放入占用图的子元素（占用图已满、或超过 `MaximumRowsOrColumns` 限行）不参与排列，其单元格设为 `display: none`（根视图仍保留挂载，帧为 `0 × 0`）。
- **裁剪**：每个单元格与根视图固定设置 `overflow_hidden`，子元素超出瓦片或面板的部分被矩形裁剪（不随圆角变化）。
- **响应式**：`orientation`、`item_width` / `item_height`、对齐、`maximum_rows_or_columns`、`background`、外观（浅 / 深 / 高对比度）与每个子元素的跨度信号变化会在下一次提交重新计算并落到新的瓦片几何、子元素偏移与背景色，没有过渡帧。
- **RTL**：`VariableSizedWrapGrid` 没有 RTL 镜像，瓦片始终从物理左上角排布（RTL 容器中 2 个 100 × 100 子元素仍在 `x = 0` 与 `x = 100`）；整组对齐的 `Left` / `Right` 同样按物理左右计算。

## 无障碍

`VariableSizedWrapGrid` 是布局面板，本身不提供 UIA 角色、焦点、键盘操作或 Tab 停靠点；子元素保留各自的无障碍语义、焦点顺序与交互。返回元素实现 `Accessible`，调用方可用 `.label(...)` 给整个面板命名，子元素可各自设置标签（样张中的四个矩形分别带 `Red rectangle` 等标签，Orientation 单选组在 UI Automation 中可定位）。sizer 设置了 `accessibility_elements_hidden(true)` 与 `pointer_events(None)`，不进入无障碍树也不拦截指针；未排列子元素的单元格不渲染，但子元素本身仍保留挂载。

## 动效

**VariableSizedWrapGrid 没有官方动效。** 它是 `Panel` 而非 `Control`，没有 `ControlTemplate`、`VisualStateGroup`、`Storyboard`、`ThemeTransition`、`AnimatedIcon` 或 Composition 关键帧。上游 [`VariableSizedWrapGrid_Partial.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/dxaml/lib/VariableSizedWrapGrid_Partial.cpp)、[`VariableSizedWrapGrid_Partial.h`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/dxaml/lib/VariableSizedWrapGrid_Partial.h)、[`VariableSizedWrapGrid_OccupancyMap.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/dxaml/lib/VariableSizedWrapGrid_OccupancyMap.cpp)、[`WrapGrid_Partial.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/dxaml/lib/WrapGrid_Partial.cpp) 中没有 `Storyboard` / `Transition` / `Animation` / `VisualState` / `Composition` 引用；官方 Gallery 样例 `VariableSizedWrapGridPage.xaml` / `VariableSizedWrapGridPage.xaml.cs` 也没有过渡，Orientation 单选组直接改 `Control1.Orientation`。

本库不添加隐式布局过渡、移动补间或动画。`orientation`、`item_width` / `item_height`、对齐、`maximum_rows_or_columns`、`background` 与子元素跨度的变化在下一次提交直接落到新几何或新颜色；减少动效开关不会改变行为，因为本来就没有动画分支。无窗口测试在首次挂载、按钮按压切换 Orientation、跨度信号变化、`item_width` / `background` 响应式更新、放宽与收紧 `MaxWidth` / `MaxHeight` 回流及浅色到深色外观切换后检查 `MountBatch`，断言没有 `LayoutAnimation`、`Animation` 或 `AnimationBindings` 项。

原生探针在私有隐藏桌面上运行，切换 Orientation 后只等待布局稳定到最终几何（不采样过渡帧），截图确认最终几何与颜色，见[验证](#验证)与 [Windows 验证记录](../validation-windows.md#variablesizedwrapgrid)。

## 已知偏差

- **NSH 不暴露测量 / 排列覆盖**：WinUI 在一个布局过程中同步完成测量与排列；本库用隐藏 sizer + 绝对单元格 + `watch_measure` 的收敛方式实现，自动瓦片尺寸、约束检测与子元素居中偏移需要多轮提交才能稳定。首帧或外部约束放宽后可能短暂使用上一轮尺寸，直到 `watch_measure` 与 `effect` 收敛；无窗口测试按提交批次刷新后断言最终几何。
- **约束轴判定是启发式**：通过根槽尺寸与 sizer 写入值是否相差超过 `1.0` DIP 判断轴是否受约束，且一旦判为受约束就保持到面板重建。受约束轴把去掉该轴约束后的自然期望尺寸写回 sizer（放宽 `.max_w` / `.max_h` 或父槽变宽时自动尺寸面板会重新换行并长回自然尺寸），但之后的排列仍以当前观察到的根槽作为有限可用空间；因此约束解除后若根槽恰好等于自然尺寸，`Center` / `Right` / `Bottom` / `Stretch` 仍会按有限可用空间计算对齐偏移（始终无界的全新面板偏移为 `0`），与 WinUI 每次测量按父级实际约束重新决定可用空间略有不同。需要该语义时可重建面板。
- **自动瓦片尺寸 + 跨度的首个瓦片**：`ItemWidth` / `ItemHeight` 为自动且第一个子元素跨度大于 `1` 时，首个瓦片保持子元素自然尺寸并居中（而不是拉伸到整个跨度的期望尺寸）；首个瓦片仍按当前可用尺寸夹取 `MaxWidth` / `MaxHeight`。其他瓦片与固定尺寸瓦片按上游跨度公式排列。可用空间被夹取的跨度让子元素自然尺寸可能小于跨度槽，单元格按实际排列槽而不是名义 `item × span` 测量。
- **首个子元素决定自动瓦片尺寸**：与上游一致取第一个子元素的期望尺寸，不除以行 / 列数与跨度；如果第一个子元素本身尺寸依赖瓦片（例如自动尺寸的拉伸子元素），会得到其自然内容尺寸，而不是按 WinUI 的嵌套测量顺序重新展开。
- **子元素对齐**：NSH 中显式设置 `.self_center()` / `.self_end()` 的子元素偏移会被保留；默认 `Stretch` 由面板接管子元素的相对 `left` / `top` 模拟居中，因此调用方给子元素设置的相对 `left` / `top` 会被覆盖。`.self_start()` 在 NSH 中与默认 `Stretch` 无法区分，会像默认一样居中；子元素大于瓦片时偏移退化为 `0`（停在左上）。
- **裁剪范围与时机**：WinUI 只在期望尺寸超过布局槽或子元素超出瓦片时施加布局裁剪；本库对根视图与每个单元格固定设置 `overflow: hidden`，负外边距、变换或故意越界的内容也会被裁到瓦片与面板边界，裁剪为矩形，不随圆角变化。
- **未排列子元素**：占用图放不下的子元素被隐藏（`display: none`，帧为 `0 × 0`）但仍挂载；WinUI 不排列他们且不会把它们放进可视树，若需要区分“已挂载但未排列”请检查返回帧是否为零尺寸或重建子元素列表。
- **跨度夹取与非法值归一**：跨度不大于 `0` 按 `1`、大于 `1024` 夹到 `1024`（上游为 32 位整数上限）；`item_width` / `item_height` 的有限负值归 `0`、`NaN` 与 `±∞` 按自动；`maximum_rows_or_columns` 不大于 `0` 视为不限行。
- **上游 `Horizontal` 对齐计数怪癖保留**：上游 `ComputeHorizontalAndVerticalAlignment` 在读取 `get_Orientation()` 之前就使用 `isHorizontal`，因此宽度偏移始终按 `line_count`、高度偏移始终按 `items_per_line` 计算；`Horizontal` 方向下两者交换，`HorizontalChildrenAlignment` 的居中 / 右对齐 / 拉伸与期望宽度、`VerticalChildrenAlignment` 的期望高度会与直观的“列数 / 行数”不同（例如 400 × 300 可用空间中 2 个 100 × 100 子元素在 `Horizontal` + `Center` / `Center` 下期望尺寸为 500 × 200，子元素位于 `(150, 50)` 与 `(250, 50)`）。本库按上游公式复现，未“修正”该行为。
- **空面板期望尺寸怪癖**：WinUI 的空 `VariableSizedWrapGrid` 仍执行对齐公式——有限可用空间下 `Center` / `Right` / `Bottom` / `Stretch` 的期望尺寸会等于或超过可用空间（400 × 300 下 `Center` / `Center` 为 400 × 300、`Right` / `Bottom` 因起始偏移算两次为 800 × 600），无界空间下归 `0 × 0`；本库同样复现。
- **RTL 不镜像**：瓦片与整组对齐都按物理左 / 上坐标计算，与 WinUI 一致；RTL 容器只影响外层布局，不影响瓦片顺序或镜像。
- **子元素列表不可变**：子元素在构造时通过 `VariableSizedWrapGridBuilder` 确定，不提供运行时增删 API；需要重建元素。属性、外观与跨度是响应式的。
- **布局取整**：单元格 `left` / `top` 与子元素居中偏移用 `round_to_nearest_pixel` 吸附到整点可见像素，避免分数瓦片原点把取整误差反馈给居中偏移；NSH 将布局结果取整到整 DIP，高 DPI 下与 WinUI 设备像素取整可能有 1 像素以内的差异。
- **原生层未核验项**：本轮只在 150% DPI 的私有隐藏桌面上验证了浅色、深色与高对比度预览三种外观的 Gallery 样例（Orientation 切换与四个矩形的几何、颜色）；放宽 `MaxWidth` / `MaxHeight` 后的自动尺寸回流仅由无窗口单测覆盖；未在真实系统高对比度 / 减少动效开关、真实屏幕阅读器、触摸、RTL 系统、窄窗口、多显示器或 macOS 上复验自动瓦片尺寸、跨度变化、行对齐、子元素裁剪、嵌套、未排列子元素与空面板期望尺寸；未做与真实 WinUI 运行的并排对照。

## 验证

无窗口单测位于 [`src/controls/variable_sized_wrap_grid.rs`](../../src/controls/variable_sized_wrap_grid.rs) 的 `tests` 模块，运行：

```sh
cargo test --locked -p fluent-nsh --lib controls::variable_sized_wrap_grid::tests::
```

十八项测试覆盖：

1. `settings_defaults_and_sanitization_follow_winui`：默认值（`Vertical`、自动瓦片尺寸 `NaN`、`Left` / `Top`、最大行列数 `-1`、无背景）；`fixed_item` / `sanitize_span` / `sanitize_available` 的 `NaN`、`±∞`、负值与 `1024` 上限；全部链式设置方法。
2. `gallery_vertical_layout_matches_official_sample`：Gallery 样例纵向几何——400 × 132 面板，红 `(0, 0, 44, 44)`、蓝 `(0, 48, 44, 80)`、绿 `(48, 0, 80, 44)`、黄 `(48, 48, 80, 80)`；根视图透明背景与 `overflow_hidden`；无动画项。
3. `gallery_horizontal_layout_matches_official_sample`：同一组矩形横向变为 400 × 220，红 `(0, 0, 44, 44)`、蓝 `(44, 4, 44, 80)`、绿 `(4, 88, 80, 44)`、黄 `(4, 136, 80, 80)`；无动画项。
4. `gallery_orientation_switches_between_vertical_and_horizontal_without_animation`：按钮切换 Orientation 后几何在纵向 / 横向之间往返，布局帧更新，全程无动画项。
5. `official_wrap_positions_match_winui_integration_tests`：8 个 100 × 100 子元素放进 300 × 300 面板，纵向 `(100 × (i / 3), 100 × (i % 3))`、横向 `(100 × (i % 3), 100 × (i / 3))`；无动画项。
6. `row_and_column_spans_match_winui_integration_tests`：官方跨度样例（横向，300 × 300，item0 列跨 2、item2 行跨 2）的 7 个子元素几何（含跨度槽内居中偏移）与第 8 个未排列子元素的零尺寸帧 / `display: none` 单元格；无动画项。
7. `maximum_rows_or_columns_limits_the_line_and_non_positive_values_do_not`：自动尺寸面板 `maximum_rows_or_columns = 3` 得到 300 × 300 且 8 个 100 × 100 子元素按每列 3 个回绕；设置 `0` 不限行，得到一列 8 个（100 × 800）。
8. `children_alignment_offsets_follow_winui`：默认 `Left` / `Top`、`Center` / `Center`、`Right` / `Bottom`、`Stretch` / `Stretch` 在 400 × 300（`Stretch` 为 500 × 300）下的子元素坐标；无动画项。
9. `auto_item_sizes_take_the_first_child_desired_size`：双自动轴时取首个 60 × 40 子元素得到 60 × 120 面板（第二个 200 × 200 子元素溢出并保持左上、第三个回到 60 × 40）；固定 50 DIP 宽、自动高取首个 30 高子元素得到 50 × 60 面板且子元素拉伸到 50 宽；无动画项。
10. `reactive_item_width_background_and_appearance_apply_immediately`：按钮切换 `item_width`（50 → 80，子元素居中 `x = 15`）、`background`（红 → 蓝）及浅色到深色外观切换（红/蓝 → 黄）；全程无动画项。
11. `reactive_spans_reflow_the_grid_without_animation`：按钮把 item0 的 `column_span` 在 `1` 与 `2` 间切换，面板在 200 × 100 与 300 × 100 间变化，item0 居中于 `x = 50`、item1 移到 `x = 200`，再切回原样；无动画项。
12. `relaxing_max_width_reflows_auto_sized_panel`：`Horizontal` 方向自动尺寸面板，响应式 `.max_w` 在 `200` 与 `400` 间切换——`200` 时 8 个 100 × 100 子元素为 2 列 × 4 行、面板 `200 × 400`；放宽到 `400` 后重新换行为 4 列 × 2 行、面板 `400 × 200`；再收紧回 `200` 恢复原样；全程无动画项。
13. `relaxing_max_height_reflows_auto_sized_panel`：`Vertical` 方向自动尺寸面板，响应式 `.max_h` 在 `200` 与 `400` 间切换——`200` 时为 4 列 × 2 行、面板 `400 × 200`；放宽到 `400` 后为 2 列 × 4 行、面板 `200 × 400`；再收紧回 `200` 恢复原样；全程无动画项。
14. `hidden_children_still_occupy_tiles_like_winui`：中间子元素 `.hidden()` 仍占中间瓦片，面板 100 × 300，第三个子元素位于 `y = 200`；无动画项。
15. `oversized_children_stay_at_start_and_are_clipped_by_tile_and_panel`：100 × 100 瓦片中的 200 × 200 子元素停在 `(0, 0)` 并保持 200 × 200 排列尺寸，瓦片与面板均 `overflow_hidden`，面板默认背景透明；无动画项。
16. `right_to_left_layout_keeps_physical_tile_positions`：RTL 容器中横向瓦片仍位于物理 `x = 0` 与 `x = 100`；无动画项。
17. `pure_layout_matches_official_span_example_and_alignment_quirk`：直接对纯布局函数断言官方跨度样例的期望尺寸与 8 个槽位。
18. `pure_layout_reproduces_horizontal_alignment_count_quirk_and_empty_panel`：`Horizontal` + `Center` / `Center` 的期望尺寸 500 × 200 与槽位 `(150, 50)` / `(250, 50)`（上游对齐计数怪癖）；空面板 `Left` / `Top` 0 × 0、`Center` / `Center` 400 × 300、`Right` / `Bottom` 800 × 600、`Stretch` 400 × 300、无界 0 × 0。

独立样张 [`showcase/src/bin/variable_sized_wrap_grid.rs`](../../showcase/src/bin/variable_sized_wrap_grid.rs) 复刻 Gallery VariableSizedWrapGrid 样例：400 DIP 宽面板，44 DIP 瓦片，`MaximumRowsOrColumns = 3`，红 44 × 44、蓝 44 × 80（行跨 2）、绿 80 × 44（列跨 2）、黄 80 × 80（2 × 2）；Orientation 单选组默认 Vertical，可切 Horizontal。通过 `cargo build --locked -p fluent-nsh-showcase --bin variable_sized_wrap_grid` 只构建这一个样张。

原生探针 [`scripts/windows/smoke_variable_sized_wrap_grid.py`](../../scripts/windows/smoke_variable_sized_wrap_grid.py) 在私有隐藏桌面（`hidden_desktop`）上运行样张，以投递窗口消息点击单选组、通过 UI Automation 读取选中状态、PrintWindow 截图取色，不占用鼠标、不聚焦或激活窗口；`light`、`dark`、`high-contrast-preview` 三个用例全部通过，验证：

- 默认 Vertical 选中、Horizontal 未选中；四个矩形的颜色区域相对红色左上角的 DIP 坐标与尺寸为红 `(0, 0, 44, 44)`、蓝 `(0, 48, 44, 80)`、绿 `(48, 0, 80, 44)`、黄 `(48, 48, 80, 80)`（容差 2.5 DIP）。
- 点击 Horizontal 后单选状态切换、矩形改为横向坐标红 `(0, 0, 44, 44)`、蓝 `(44, 4, 44, 80)`、绿 `(4, 88, 80, 44)`、黄 `(4, 136, 80, 80)`；再点 Vertical 恢复原样。
- 每种主题的页面画布颜色与主题一致（浅色 `(243, 243, 243)`、深色 `(32, 32, 32)`、高对比度预览 `(0, 0, 0)`），截图保存在 `target/variable_sized_wrap_grid-smoke/<case>/<theme>-vertical.png` 与 `<theme>-horizontal.png`。
- 切换 Orientation 后只等待布局稳定到最终几何，没有过渡帧或延迟。

完整命令结果与未验证项见 [Windows 验证记录](../validation-windows.md#variablesizedwrapgrid)。

## 相关

- [Canvas](canvas.md)：绝对定位的 Panel，同为无模板、无动画的布局面板。
- [Grid](grid.md)：行列布局的 Panel，同样支持固定尺寸单元格与无动画。
- [StackPanel](stack-panel.md)：单线堆叠的 Panel，同样继承 `Panel` 而非 `Control`。
- [Border](border.md)：装饰容器，提供 `Padding` / 描边 / 圆角 / 背景。
- [WinUI 样式规范](../winui-style-guide.md)：控件几何与基准。
