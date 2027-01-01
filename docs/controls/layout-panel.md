# LayoutPanel

可组合的非虚拟化布局面板。WinUI 里这是实验性的 `Microsoft.UI.Xaml.Controls.LayoutPanel`（`[MUX_PREVIEW]`），本库对应 `fluent_layout_panel`：把子元素交给 `Layout` 属性指定的布局（本库的 `LayoutPanelLayout` / `NonVirtualizingLayout`）测量与排列，并在布局外应用 `Padding`、`BorderBrush` / `BorderThickness`、`CornerRadius` 与 `Panel.Background`。`Layout` 为空时退化为 WinUI 的空布局语义：所有子元素按内部可用尺寸测量，再重叠排列在完整内部矩形。本库同时提供 WinUI 内置 `StackLayout` 与 `UniformGridLayout` 的非虚拟化实现，以及可自定义的 `NonVirtualizingLayout` 接口。它继承 `Panel` 而不是 `Control`，没有模板、视觉状态、焦点、键盘处理或动画。

实现位于 [`src/controls/layout_panel.rs`](../../src/controls/layout_panel.rs)，独立样张是 [`showcase/src/bin/layout_panel.rs`](../../showcase/src/bin/layout_panel.rs)，原生探针是 [`scripts/windows/smoke_layout_panel.py`](../../scripts/windows/smoke_layout_panel.py)。

## 上游出处

| 项 | 依据 |
| --- | --- |
| 类语义与自身属性：`Layout`（默认 `null`）、`Padding`、`BorderBrush`、`BorderThickness`、`CornerRadius`；继承 `Panel`，`Panel.Background` 默认 `null`；实验性预览 API | [LayoutPanel 类](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.layoutpanel?view=windows-app-sdk-2.0) · [LayoutPanel.Layout](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.layoutpanel.layout?view=windows-app-sdk-2.0) · [LayoutPanel.Padding](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.layoutpanel.padding?view=windows-app-sdk-2.0) · [LayoutPanel.BorderBrush](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.layoutpanel.borderbrush?view=windows-app-sdk-2.0) · [LayoutPanel.BorderThickness](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.layoutpanel.borderthickness?view=windows-app-sdk-2.0) · [LayoutPanel.CornerRadius](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.layoutpanel.cornerradius?view=windows-app-sdk-2.0) · [Panel.Background](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.panel.background?view=windows-app-sdk-2.0) |
| 测量 / 排列公式与布局后的左上偏移 | [官方 `LayoutPanel.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/LayoutPanel/LayoutPanel.cpp) · [`LayoutPanel.h`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/LayoutPanel/LayoutPanel.h) · [`LayoutPanel.idl`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/LayoutPanel/LayoutPanel.idl) |
| 自定义布局接口与上下文：`NonVirtualizingLayout.MeasureOverride` / `ArrangeOverride`，`NonVirtualizingLayoutContext.Children` / `AvailableSize` / `LayoutOrigin` / `GetOrCreateElementAt` / `MeasureElement` / `ArrangeElement` / `DesiredSize` | [NonVirtualizingLayout](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.nonvirtualizinglayout?view=windows-app-sdk-2.0) · [NonVirtualizingLayoutContext](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.nonvirtualizinglayoutcontext?view=windows-app-sdk-2.0) · [官方 `NonVirtualizingLayout.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/Repeater/NonVirtualizingLayout.cpp) |
| 内置 `StackLayout` / `UniformGridLayout` 的默认值、流式测量、范围与排列算法 | [StackLayout 类](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.stacklayout?view=windows-app-sdk-2.0) · [StackLayout.Orientation](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.stacklayout.orientation?view=windows-app-sdk-2.0) · [StackLayout.Spacing](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.stacklayout.spacing?view=windows-app-sdk-2.0) · [UniformGridLayout 类](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.uniformgridlayout?view=windows-app-sdk-2.0) · [Orientation](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.uniformgridlayout.orientation?view=windows-app-sdk-2.0) · [MinItemWidth](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.uniformgridlayout.minitemwidth?view=windows-app-sdk-2.0) · [MinItemHeight](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.uniformgridlayout.minitemheight?view=windows-app-sdk-2.0) · [MinRowSpacing](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.uniformgridlayout.minrowspacing?view=windows-app-sdk-2.0) · [MinColumnSpacing](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.uniformgridlayout.mincolumnspacing?view=windows-app-sdk-2.0) · [ItemsJustification](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.uniformgridlayout.itemsjustification?view=windows-app-sdk-2.0) · [ItemsStretch](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.uniformgridlayout.itemsstretch?view=windows-app-sdk-2.0) · [MaximumRowsOrColumns](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.uniformgridlayout.maximumrowsorcolumns?view=windows-app-sdk-2.0) · [官方 `StackLayout.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/Repeater/StackLayout.cpp) · [`StackLayoutState.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/Repeater/StackLayoutState.cpp) · [`UniformGridLayout.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/Repeater/UniformGridLayout.cpp) · [`UniformGridLayoutState.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/Repeater/UniformGridLayoutState.cpp) · [`FlowLayoutAlgorithm.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/Repeater/FlowLayoutAlgorithm.cpp) |
| 官方测试：400 × 400 面板在 `BorderThickness (5, 10, 15, 20)` 与 `Padding (2, 4, 6, 8)` 下的子元素槽 `(7, 14, 372, 358)`、`StackLayout` 两个 50 高子元素槽 `(7, 14, 372, 50)` / `(7, 64, 372, 50)`、动态在纵向 `StackLayout` 与 `100 × 100` `UniformGridLayout` 间切换，以及自定义求和高度 / 最大宽度布局 | [`LayoutPanelTests.cs`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/LayoutPanel/APITests/LayoutPanelTests.cs) |
| Gallery 样例：560 DIP 宽 `LayoutPanel`、Card 描边、1 DIP 边框、4 DIP 圆角、12 DIP 内边距，`FeaturedTileLayout Spacing="8"` 排列九个 `Border`（高度 96 / 72 / 92 / 80 / 64 / 88 / 68 / 76 / 96，首个强调色、Padding 16 与两段文字，其余 Control 填充、Padding 12、4 圆角），`Layout` 单选组与 0..24 Spacing 滑块（步长 / 刻度 2、默认 8） | [WinUI Gallery `LayoutPanelPage.xaml`](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/LayoutPanel/LayoutPanelPage.xaml) · [`LayoutPanelPage.xaml.cs`](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/LayoutPanel/LayoutPanelPage.xaml.cs) · [`FeaturedTileLayout.cs`](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/LayoutPanel/FeaturedTileLayout.cs) |

官方 `LayoutPanel::MeasureOverride` 先算四边总内缩 `padding + borderThickness`，把可用尺寸扣减并夹到不小于 `0`：有 `Layout` 时调用 `layout.Measure(adjustedSize)` 后加回总内缩；`Layout` 为空时对每个子元素以 `adjustedSize` 调用 `Measure`，取各子元素期望尺寸的逐轴最大值再加总内缩。`ArrangeOverride` 以同样方式扣出内部尺寸：有 `Layout` 时调用 `layout.Arrange(adjustedSize)` 后加回内缩，当 `padding.left + border.left` 或 `padding.top + border.top` 不为 `0` 时把所有子元素布局槽的 `X` / `Y` 加上该偏移再重新排列；`Layout` 为空时把每个子元素都排列在 `(leftAdjustment, topAdjustment, adjustedSize.Width, adjustedSize.Height)`。本库按这些公式复现，并通过纯布局样例与官方数值测试直接断言。

## 入口与参数

```rust
fluent_layout_panel(
    settings: LayoutPanelSettings,
    children: impl FnOnce(LayoutPanelBuilder) -> LayoutPanelBuilder,
) -> impl Styled + Accessible
```

`children` 按声明顺序通过 `LayoutPanelBuilder` 添加子元素。返回元素实现 `Accessible`（其父 trait 为 `Element`）与 `Styled`，可以继续设置 `.w(...)`、`.h(...)`、`.max_w(...)`、`.label(...)`、外边距或透明度。子元素需要实现 `Element + Styled`。`LayoutPanel` 自身不添加焦点、键盘、指针或模板行为，交互子元素保留各自的语义与命中。

### `LayoutOrientation`

| 值 | 含义 |
| --- | --- |
| `LayoutOrientation::Vertical` | `StackLayout` 的默认方向：从上到下堆叠；对 `UniformGridLayout` 表示主方向纵向（先沿列向下流，再向右换列） |
| `LayoutOrientation::Horizontal` | `StackLayout` 从起点到终点排列；`UniformGridLayout` 的默认方向：从左到右流，再向下换行 |

### `UniformGridLayoutItemsJustification`

| 值 | 含义 |
| --- | --- |
| `Start`（默认） | 每行子元素从行首（左 / 上）开始 |
| `Center` | 行内子元素整体居中 |
| `End` | 行内子元素靠行尾（右 / 下） |
| `SpaceAround` | 剩余空间均分到每个子元素两侧（首尾各半份） |
| `SpaceBetween` | 剩余空间全部放在相邻子元素之间；单个子元素时靠行首 |
| `SpaceEvenly` | 剩余空间在首尾与相邻子元素之间等分 |

仅当次要轴（行的交叉轴）可用尺寸有限时才有剩余空间可分配；无界轴上按 `Start` 放置。

### `UniformGridLayoutItemsStretch`

| 值 | 含义 |
| --- | --- |
| `None`（默认） | 子元素保持有效条目尺寸 |
| `Fill` | 子元素在次要轴上增长以填满每个行槽 |
| `Uniform` | 子元素在次要轴 `Fill` 的同时，主尺寸按相同比例增长 |

### `NonVirtualizingLayout`

```rust
pub trait NonVirtualizingLayout {
    fn measure(
        &self,
        context: &mut NonVirtualizingLayoutContext<'_>,
        available_size: Size<f32>,
    ) -> Size<f32>;

    fn arrange(
        &self,
        context: &mut NonVirtualizingLayoutContext<'_>,
        final_size: Size<f32>,
    ) -> Size<f32>;
}
```

- `measure` 收到面板去掉 `padding + border` 后的内部可用尺寸（受约束轴为有限内部尺寸，自动轴为 `∞`），返回布局期望的内部尺寸；`arrange` 收到内部最终尺寸并返回布局排列出的内部尺寸。
- 布局在 `measure` 中通过 `context.measure_child(index, size)` 请求子元素期望尺寸，在 `arrange` 中通过 `context.desired_size(index)` 读取最近一次测量结果，再用 `context.arrange_child(index, bounds)` 放置子元素（内部坐标，不含面板 `padding + border`）。
- NSH 无法同步执行测量 / 排列覆盖，面板会在一轮完成后发起的后续提交中兑现子元素测量请求；同一个布局在一次收敛期间会被调用多次，布局实现应保持确定性且无副作用（读取响应式 `Prop` 订阅变化除外）。
- `NonVirtualizingLayoutContext` 的公开方法：`children_count()`、`available_size()`、`layout_origin()`（恒为 `(0, 0)`）、`measure_child(index, size)`、`desired_size(index)`、`arrange_child(index, bounds)`。越界索引返回 `0 × 0` 或被忽略；`arrange_child` 对同一子元素再次调用会替换上一个槽，未调用 `arrange_child` 的子元素单元格设为 `display: none`（仍保留挂载）。

### `LayoutPanelLayout`

| 方法 | 作用 |
| --- | --- |
| `new(layout)` | 包装一个 `impl NonVirtualizingLayout + 'static` |
| `from_rc(Rc<dyn NonVirtualizingLayout>)` / `From<Rc<dyn NonVirtualizingLayout>>` | 从已共享的布局句柄包装 |
| `as_rc()` | 取底层共享布局 |
| `From<StackLayout>` / `From<UniformGridLayout>` | 内置布局转换 |

`LayoutPanelLayout` 实现 `Clone`、`PartialEq`（按底层 `Rc` 指针是否相同比较）与 `Debug`。

### `StackLayout`

| 字段 | 类型 | 链式方法 | 默认 | 响应式 |
| --- | --- | --- | --- | --- |
| `orientation` | `Prop<LayoutOrientation>` | `orientation(..)`、`horizontal()`、`vertical()` | `Vertical` | 是 |
| `spacing` | `Prop<f32>` | `spacing(..)` | `0`（DIP） | 是 |

- `spacing` 保留有限负值（相邻子元素重叠，与 WinUI 一致）；`NaN` 与 `±∞` 归 `0`。
- 测量模仿 WinUI 流式布局算法：每个子元素以当前可用尺寸测量，根据（最多 100 项的）平均条目尺寸与间距估算主轴范围 `max(0, 条目数 × (平均条目 + spacing) - spacing)`（末项为 `0` 或与当前一致时按规则尺寸，否则按四舍五入平均），交叉轴取最大子元素期望尺寸；排列时每行只有一个子元素、不换行，交叉轴拉伸到最终面板尺寸的对应轴（可用轴无界时不拉伸），行对齐为 `Start`。

### `UniformGridLayout`

| 字段 | 类型 | 链式方法 | 默认 | 响应式 |
| --- | --- | --- | --- | --- |
| `orientation` | `Prop<LayoutOrientation>` | `orientation(..)`、`horizontal()`、`vertical()` | `Horizontal` | 是 |
| `min_item_width` | `Prop<f32>` | `min_item_width(..)` | `NaN`（取第一个子元素期望宽度） | 是 |
| `min_item_height` | `Prop<f32>` | `min_item_height(..)` | `NaN`（取第一个子元素期望高度） | 是 |
| `min_row_spacing` | `Prop<f32>` | `min_row_spacing(..)` | `0` | 是 |
| `min_column_spacing` | `Prop<f32>` | `min_column_spacing(..)` | `0` | 是 |
| `items_justification` | `Prop<UniformGridLayoutItemsJustification>` | `items_justification(..)` | `Start` | 是 |
| `items_stretch` | `Prop<UniformGridLayoutItemsStretch>` | `items_stretch(..)` | `None` | 是 |
| `maximum_rows_or_columns` | `Prop<i32>` | `maximum_rows_or_columns(..)` | `-1`（不限） | 是 |

- `min_item_width` / `min_item_height` 为 `NaN` 时取第一个子元素的期望尺寸；有限负值归 `0`，其他非有限值按自动处理。负的 `min_row_spacing` / `min_column_spacing` 归 `0`，非有限值按 `0`。
- `maximum_rows_or_columns` 只有正数限制每行条目数；与 WinUI 一样 `0` 按 `1` 处理，其它非正值不限行。
- 布局把 `Orientation` 映射为流式方向：`Horizontal` 时主轴为高度、次轴为宽度（先行后换行），`Vertical` 时主轴为宽度、次轴为高度（先列后换列）。`min_row_spacing` / `min_column_spacing` 按方向映射为行距或列距，有效条目尺寸取首个被测量子元素的期望尺寸与最小值的较大者；`Fill` / `Uniform` 的额外像素按上游截断规则分配（先把次轴余量均分到条目，`Uniform` 再按次轴填充比例计算主轴增量），每行再按 `items_justification` 放置剩余空间。

### `LayoutPanelSettings`

| 字段 | 类型 | 链式方法 | 默认 | 响应式 |
| --- | --- | --- | --- | --- |
| `layout` | `Prop<Option<LayoutPanelLayout>>` | `layout(..)`、`layout_prop(..)`、`clear_layout()` | `None`（`Layout = null` 的空布局语义） | 是 |
| `padding` | `Prop<Edges<f32>>` | `padding(..)`、`padding_all(..)` | 四边 `0` | 是 |
| `border_brush` | `Option<Prop<AdaptiveColor>>` | `border_brush(..)` | `None`（`BorderBrush = null`，不绘制） | 是，随浅 / 深 / 高对比度自适应 |
| `border_thickness` | `Prop<Edges<f32>>` | `border_thickness(..)`、`border_thickness_all(..)` | 四边 `0` | 是 |
| `corner_radius` | `Prop<Corners<f32>>` | `corner_radius(..)`、`corner_radius_all(..)` | 四角 `0` | 是 |
| `background` | `Option<Prop<AdaptiveColor>>` | `background(..)` | `None`（`Panel.Background = null`，不绘制） | 是，随浅 / 深 / 高对比度自适应 |

- `layout` 可以用响应式 `Prop<Option<LayoutPanelLayout>>` 在多个布局（包括 `None`）之间切换；切换时面板清空子元素测量缓存并按新布局重算。
- `padding`、`border_thickness`、`corner_radius` 的负值、`NaN` 与 `±∞` 归 `0`（NSH 不接受负的 padding / 描边 / 圆角）；`border_thickness` 即使 `border_brush` 为 `None` 也始终占据布局空间。
- `background` 是 `AdaptiveColor`，默认不绘制；`border_brush` 默认为 `None`，描边使用透明色占位。

### `LayoutPanelBuilder`

| 方法 | 作用 |
| --- | --- |
| `new()` | 空的子元素列表 |
| `child(element)` | 按声明顺序追加一个子元素 |

- 子元素列表在构造时确定，不提供运行时增删子元素的集合 API；需要改变列表时重建面板。`layout`、内边距、描边、圆角、背景、外观以及自定义布局读取的响应式 `Prop` 都可以只改信号。
- 每个子元素被放入自己的绝对定位单格单元格；面板会在单元格内通过相对 `left` / `top` 复现 WinUI 默认 `Stretch` 对齐的居中偏移。子元素自己的 `.self_center()` / `.self_end()`（或相对 `left` / `top`）决定偏移是否由面板接管；调用方给子元素设置的相对 `left` / `top` 会被面板覆盖。
- 面板不占用子元素的 `ElementRef`：子元素帧通过包装元素上的非侵入式 `.on_layout(...)` 监听读取，调用方或子元素自己绑定的 `ElementRef`、`on_layout` 监听与其他回调都会保留并继续触发。

```rust
use fluent_nsh::controls::{
    LayoutPanelSettings, NonVirtualizingLayout, NonVirtualizingLayoutContext,
    StackLayout, fluent_layout_panel,
};
use nsh_core::prelude::*;

let panel = fluent_layout_panel(
    LayoutPanelSettings::new()
        .layout(StackLayout::new().vertical().spacing(8.0_f32))
        .padding_all(12.0_f32)
        .border_brush(AdaptiveColor::rgb(0xCCCCCC, 0x333333))
        .border_thickness_all(1.0_f32)
        .corner_radius_all(4.0_f32),
    |panel| panel.child(first).child(second),
);
```

### 自定义 `Layout` 示例

```rust
use fluent_nsh::controls::{
    LayoutPanelLayout, LayoutPanelSettings, NonVirtualizingLayout,
    NonVirtualizingLayoutContext, fluent_layout_panel,
};
use nsh_core::prelude::*;

struct SumStackLayout;

impl NonVirtualizingLayout for SumStackLayout {
    fn measure(
        &self,
        context: &mut NonVirtualizingLayoutContext<'_>,
        available_size: Size<f32>,
    ) -> Size<f32> {
        let mut width = 0.0_f32;
        let mut height = 0.0_f32;
        for index in 0..context.children_count() {
            let desired = context.measure_child(index, available_size);
            width = width.max(desired.width);
            height += desired.height;
        }
        Size::new(width, height)
    }

    fn arrange(
        &self,
        context: &mut NonVirtualizingLayoutContext<'_>,
        final_size: Size<f32>,
    ) -> Size<f32> {
        let mut y = 0.0_f32;
        for index in 0..context.children_count() {
            let desired = context.desired_size(index);
            context.arrange_child(
                index,
                Bounds::new(
                    Point::new(0.0, y),
                    Size::new(final_size.width, desired.height),
                ),
            );
            y += desired.height;
        }
        Size::new(final_size.width, y)
    }
}

let panel = fluent_layout_panel(
    LayoutPanelSettings::new().layout(LayoutPanelLayout::new(SumStackLayout)),
    |panel| panel.child(first).child(second),
);
```

## 布局与渲染语义

- **实现方式**：NSH 的布局基于 CSS / Taffy，不暴露 `MeasureOverride` / `ArrangeOverride`。面板根视图是相对定位、`flex_none`、`overflow_hidden` 的容器，带 CSS padding / border / radius / background；根内放一个不透明但参与文档流的隐藏 sizer（宽高由信号驱动，`opacity: 0`、不接收指针且对无障碍隐藏），以及每个子元素一个绝对定位、裁剪的单元格。根与每个单元格通过 `watch_measure` 观察帧，子元素自身的帧通过其节点上的 `.on_layout(...)` 监听读取（不改写子元素的 `ElementRef` 或已有监听）；单元格观察同时记录产生该帧的单元格模式与槽位。`effect` 调用纯布局函数计算期望尺寸与每个子元素槽，把 sizer 宽高、单元格位置 / 尺寸 / `display`、子元素 `left` / `top` 偏移写回信号。CSS 绝对定位的包含块是根的 padding box，因此单元格的全局原点等于 `border + padding + slot`。
- **空布局（`Layout = null`）**：与官方一致，每个子元素以去掉 `padding + border` 的内部可用尺寸测量，期望尺寸取所有子元素期望的逐轴最大值再加内缩（无子元素时为内缩）；排列时每个子元素都放入完整内部矩形并重叠在 `(padding.left + border.left, padding.top + border.top)`，子元素默认按内部槽拉伸或居中。
- **有布局**：`measure` / `arrange` 接收并返回内部坐标；面板把 `arrange_child` 给出的槽加上 `padding.left + border.left` 与 `padding.top + border.top` 后写入单元格，最终期望尺寸是布局 `measure` 返回值加四边 `padding + border`。
- **子元素测量与缓存**：`measure_child` 按 `(子元素索引, 约束)` 缓存期望尺寸，约束由宽 / 高两个可选有限值组成（`None` 表示无界 `∞`）；同一约束的重复请求直接返回缓存值。尚缺的约束会用单调递增的令牌编码到单元格的离屏位置（远在根左侧），由该单元格的 `watch_measure` 回报帧尺寸；令牌与请求的映射保存在待处理表中，因此旧布局或样式尚未生效时观察到的帧不会被误记到新请求上。新约束兑现后 `effect` 会重新调用布局直到所有请求都有结果，再应用排列。
- **子元素尺寸变化后的失效**：排列状态下，子元素在单元格内报告的帧尺寸应当填满槽（自动尺寸子元素被拉伸到槽）或等于布局为该子元素测得的期望尺寸（显式尺寸子元素小于或大于槽）。当某个轴既不符合槽尺寸也不符合已缓存的期望尺寸时，说明子元素自身尺寸在测量后发生了变化（例如显式高度从 20 改为 80，或从 80 缩回 20）；面板清除该子元素的测量缓存与该子元素尚未兑现的测量令牌，再让布局重新请求测量并应用新槽。触发失效的槽位 / 观察尺寸 / 期望尺寸组合会记录在保护项中，重新测量后若仍出现同一组合（例如布局把子元素约束在比其显式尺寸更小的槽内）则不再重复失效，避免测量与布局振荡；观察结果与槽或期望尺寸一致后保护项清除，后续变化可再次触发。
- **尺寸约束检测**：根 `watch_measure` 把观察到的根槽尺寸与上一轮 sizer 实际写入值加内缩比较，差值超过 `1.0` DIP 就把该轴记为受约束并保持到面板重建（粘性启发式，与 Viewbox / VariableSizedWrapGrid 一致）。未受约束的轴把 `∞` 作为布局可用空间（对应 WinUI 自动尺寸面板或父级无界测量），受约束轴使用观察到的内部尺寸。受约束轴上的 sizer 报告去掉该轴约束后的自然期望尺寸（宽度受约束时以 `width = ∞`、保留当前可用高度重算并取宽度；高度对称），使外部 `MaxWidth` / `MaxHeight` 放宽时自动尺寸面板能长回自然尺寸并重新排列；排列仍使用当前观察到的根槽作为内部最终尺寸。
- **默认 `Stretch` 对齐**：子元素在自己的单元格内以单格 `1fr × 1fr` 排列，显式尺寸小于槽时由面板通过相对 `left` / `top` 平移居中（`max((槽 - 子元素尺寸) / 2, 0)` 并吸附到整像素）；若子元素设置了 `.self_center()` / `.self_end()` 导致其 CSS 起点不是槽起点（观察到的帧原点减去已应用偏移超过 `0.01`），面板保留子元素自己的对齐偏移。子元素比槽大时居中偏移退化为 `0`（停在左上）。
- **测量单元格与排列单元格**：测量阶段单元格使用 `display: block`、`Width: max-content`、`Height: auto` 与 `MaxWidth` / `MaxHeight` 约束（宽高可分别固定或自动）；排列阶段单元格切回 `display: grid` 且 `grid-template-columns/rows: 1fr`，尺寸为 `px` 槽宽高；未排列（布局未调用 `arrange_child`）时设为 `display: none`，仍保持子元素挂载，其帧为 `0 × 0` 且不参与绘制 / 命中。
- **裁剪与外观**：根视图与每个单元格固定 `overflow_hidden`；子元素超出槽或面板的部分被矩形裁剪（不随圆角变化）。`corner_radius` 逐角支持，`background` 绘制在描边下方（NSH `border-box` 行为，未实现 `BackgroundSizing`）；`border_brush = None` 时不绘制描边但 `border_thickness` 仍占布局空间。`padding` / 描边 / 圆角 / 背景 / 描边颜色是响应式 `Prop`，外观变化在下一次提交直接生效。
- **RTL**：`LayoutPanel` 与内置布局都按物理左 / 上坐标排列，RTL 容器只影响外层镜像，不改变布局槽或面板偏移；`StackLayout` / `UniformGridLayout` 也不镜像（与 WinUI 的布局列槽行为一致，测试断言物理槽位）。
- **响应式**：`layout`、内边距、描边、圆角、背景、外观（浅 / 深 / 高对比度）以及自定义布局在 `measure` / `arrange` 中读取的 `Prop` 信号变化会在下一次提交触发重算并落到新槽位 / 新样式，无过渡帧；子元素自身显式尺寸变化通过上述失效机制触发重新测量与后续槽位移动。

## 无障碍

`LayoutPanel` 是布局面板，本身不提供 UIA 角色、焦点、键盘操作或 Tab 停靠点；子元素保留各自的无障碍语义、焦点顺序与交互。返回元素实现 `Accessible`，调用方可用 `.label(...)` 给整个面板命名（样张为 `LayoutPanel sample`），子元素可各自设置标签（样张中九个 `Border` 内的 `TextBlock` 分别暴露 `Featured item`、`Second`、`Third (taller)` 等文本节点，Layout 单选组与 Spacing 滑块可在 UI Automation 中定位）。隐藏 sizer 设置了 `accessibility_elements_hidden(true)` 与 `pointer_events(None)`，不进入无障碍树也不拦截指针；未排列子元素的单元格 `display: none`，不绘制也不可命中，但子元素本身仍保留挂载。

## 动效

**LayoutPanel 没有官方动效。** 它是 `Panel` 而非 `Control`，没有 `ControlTemplate`、`VisualStateGroup`、`Storyboard`、`ThemeTransition`、`AnimatedIcon` 或 Composition 关键帧。上游 [`LayoutPanel.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/LayoutPanel/LayoutPanel.cpp)、[`LayoutPanel.h`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/LayoutPanel/LayoutPanel.h)、[`StackLayout.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/Repeater/StackLayout.cpp)、[`UniformGridLayout.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/Repeater/UniformGridLayout.cpp) 与 [`FlowLayoutAlgorithm.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/Repeater/FlowLayoutAlgorithm.cpp) 中没有 `Storyboard` / `Transition` / `Animation` / `VisualState` / `Composition` 引用；官方 Gallery 样例 `LayoutPanelPage.xaml` / `LayoutPanelPage.xaml.cs` 与 `FeaturedTileLayout.cs` 也没有过渡，Layout 单选组直接改 `LayoutPanel1.Layout`，Spacing 滑块直接改两个布局的 `Spacing`。上游 `LinedFlowLayout` 的过渡提供器只服务于 `ItemsRepeater` 的条目过渡，`LayoutPanel` 从不调用它。

本库不添加隐式布局过渡、移动补间或动画。`layout` 切换、内边距 / 描边 / 圆角 / 背景变化、布局 `Spacing` 与自定义布局属性变化在下一次提交直接落到新几何或新颜色；减少动效开关不会改变行为，因为本来就没有动画分支。官方继承自 `Panel` 的 `BackgroundTransition` / `ChildrenTransitions` 属性在本库未实现（与 Canvas、Grid、StackPanel、VariableSizedWrapGrid 一致）。无窗口测试在首次挂载、按钮按压切换 `Layout`、布局切换（`StackLayout` ↔ `UniformGridLayout`、清空 / 恢复 `Layout`）、方向 / 间距 / 内边距 / 描边 / 圆角 / 背景响应式更新、`MaxWidth` / `MaxHeight` 放宽与收紧、子元素对齐与外观切换以及 RTL 场景后检查 `MountBatch`，全部断言没有 `LayoutAnimation`、`Animation` 或 `AnimationBindings` 项。

原生探针在私有隐藏桌面上运行，切换 Layout、把 Spacing 从 8 调到 24 再恢复、再切回 Layout 后只等待布局稳定到最终几何（不采样过渡帧），通过颜色区域与 UI Automation 文本边界确认最终几何与主题颜色，见[验证](#验证)与 [Windows 验证记录](../validation-windows.md#layoutpanel)。

## 已知偏差

- **NSH 不暴露测量 / 排列覆盖**：WinUI 在一个布局过程中同步完成测量与排列；本库用隐藏 sizer + 绝对单元格 + `watch_measure` 的收敛方式实现，自定义布局与内置布局需要多轮提交才能把所有子元素测量请求兑现并稳定。首帧或外部约束放宽后可能短暂使用上一轮尺寸，直到 `watch_measure` 与 `effect` 收敛；无窗口测试与原生探针按提交 / 布局稳定后的最终几何断言。
- **子元素期望尺寸缓存**：缓存按 `(子元素索引, 宽 / 高约束)` 保存；子元素在排列单元格中报告出既不符合槽尺寸也不符合缓存期望尺寸的帧时，面板会清除该子元素缓存并重新测量（显式尺寸增大、缩小或溢出旧槽都能触发）。但如果子元素内容变化后排列帧尺寸不变（例如自动尺寸子元素被拉伸到槽内，文字改变或内容缩小但外框仍等于槽尺寸），面板无法从帧观察中发现变化，不会自动重新测量，直到布局、内边距、面板尺寸或外部约束变化导致新的约束请求，或重建面板；布局在 `measure` / `arrange` 中未通过 `measure_child` 为该子元素请求测量的自定义布局也不会参与这种失效判断。需要在内容变化后强制刷新时，可改变约束或重建面板。
- **约束轴判定是启发式**：通过根槽尺寸与 sizer 写入值是否相差超过 `1.0` DIP 判断轴是否受约束，且一旦判为受约束就保持到面板重建。受约束轴把去掉该轴约束后的自然期望尺寸写回 sizer（放宽 `MaxWidth` / `MaxHeight` 或父槽变宽时自动尺寸面板会重新排列并长回自然尺寸），但布局的 `available_size` 在受约束轴上取当前观察到的内部尺寸、未受约束轴取 `∞`；约束解除后若根槽恰好等于自然尺寸，面板仍按有限内部尺寸计算，与 WinUI 每次测量按父级实际约束重新决定可用空间略有不同。需要重置约束状态时可重建面板。
- **布局多次调用要求确定性**：为了兑现新增子元素测量请求，同一个布局可能在同一轮收敛中多次被调用，期间返回的期望尺寸可能暂时使用旧的缓存值或 `0 × 0`。自定义布局必须是纯函数式的（或在响应式信号之外不保留跨调用状态）；不要依赖单次调用中的副作用。布局在 `measure` / `arrange` 中读取的响应式 `Prop` 会订阅变化，但布局内部其它外部状态变化不会通知面板失效；需要重新布局时改信号或重建。
- **布局上下文精简**：本库的 `NonVirtualizingLayoutContext` 暴露按索引的 `children_count` / `available_size` / `layout_origin` / `measure_child` / `desired_size` / `arrange_child`；没有 WinUI 的 `GetOrCreateElementAt` 回收、`InitializeForContext` / `UninitializeForContext`、`MeasureInvalidated` / `ArrangeInvalidated` 事件、`LayoutPanel.Layout` 的虚拟化布局（`VirtualizingLayout`）与 `ItemsRepeater` 集成，也没有布局过渡提供器。`StackLayout` / `UniformGridLayout` 是内置的非虚拟化实现，只排布面板的固定子元素列表，不提供条目回收、容器状态或虚拟化范围。
- **`UniformGridLayout` 首个子元素决定条目尺寸**：与上游一致，有效条目尺寸取第一个被测量的子元素期望尺寸与 `min_item_width` / `min_item_height` 的较大者（`NaN` 时取子元素）；实现只测量第一个子元素，其他子元素的期望尺寸不参与条目尺寸计算，排列槽由有效条目尺寸、间距、拉伸与对齐决定。自动尺寸依赖首个被测量子元素，首个按可用行 / 列槽测量；若首个是高度依赖槽的拉伸子元素，其自然期望与 WinUI 的嵌套顺序可能不同。
- **`StackLayout` 的平均条目范围近似**：为贴近上游流式布局，测量按最多 100 项的模拟缓冲区计算平均条目尺寸（末项为 `0` 或与当前一致时按规则尺寸，否则四舍五入平均）与主轴范围；排列按单条目不换行流计算，交叉轴在有限最终尺寸下拉伸到面板内部尺寸，可用轴无界时不拉伸。该算法已覆盖官方 Gallery 与测试用例，但不承诺复现 `ItemsRepeater` 虚拟化分页、容器回收或滚动锚点的逐项状态。
- **子元素对齐**：面板默认让子元素在槽内居中以模拟 WinUI 默认 `Stretch`；显式设置 `.self_center()` / `.self_end()` 的子元素偏移会被保留；给子元素设置的相对 `left` / `top` 会被面板覆盖。`.self_start()` 在 NSH 中与默认 `Stretch` 无法区分，会像默认一样居中。子元素大于槽时居中偏移退化为 `0`（停在左上）。偏移经 `round_to_nearest_pixel` 吸附到整点可见像素，NSH 布局结果也取整到整 DIP，高 DPI 下与 WinUI 设备像素取整可能有 1 像素以内差异。
- **裁剪范围与时机**：WinUI 只在期望尺寸超过布局槽时施加布局裁剪；本库对根视图与每个单元格固定设置 `overflow: hidden`，负外边距、变换或故意越界的内容也会被裁到槽与面板边界，裁剪为矩形，不随 `corner_radius` 圆角变化。
- **`BackgroundSizing` 未实现**：WinUI `LayoutPanel` 本身没有 `BackgroundSizing` 属性，`Panel.Background` 按 NSH 的 `border-box` 裁剪绘制在描边下方；描边不透明时外观一致，描边半透明或透明时背景会延伸到描边区域（与 Grid / StackPanel 相同）。
- **`Panel.BackgroundTransition` / `ChildrenTransitions` 未实现**：这两个属性在官方由 `Panel` 继承提供，但本库面板控件均未实现，LayoutPanel 也不提供任何过渡；背景与子元素变化即时生效。
- **非法值归一**：`padding` / `border_thickness` / `corner_radius` 的负值、`NaN` 与 `±∞` 归 `0`；`StackLayout.spacing` 保留有限负值、非有限值归 `0`；`UniformGridLayout` 的最小条目尺寸负值归 `0`、非有限值按自动，间距负值与非有限值归 `0`，`maximum_rows_or_columns` 的非正值按不限行 / `0` 按 `1` 处理；自定义布局返回的负尺寸 / 非有限槽由面板归一到 `0` 或夹到非负。
- **RTL 不镜像**：面板与内置布局都按物理左 / 上坐标放置子元素，不镜像槽位；RTL 容器只影响外层布局与外层文本方向。
- **原生层未核验项**：本轮只在 150% DPI 的私有隐藏桌面上验证了浅色、深色与高对比度预览三种外观的 Gallery 样例（默认 `FeaturedTileLayout` 九个 `Border`、切换纵向 `StackLayout`、Spacing 8 ↔ 24、恢复默认；颜色与文本位置）；高对比度预览下 `ControlFillColorDefaultBrush` 与页面同为黑色，非强调色子元素的几何由 UI Automation 文本边界核对。`UniformGridLayout` 各对齐 / 拉伸 / 最大行列数、空布局、自定义布局、子元素未排列 / 隐藏、RTL、约束放宽回流与子元素内容变化后的缓存行为仅由无窗口单测覆盖；未在真实系统高对比度 / 减少动效开关、真实屏幕阅读器、触摸、RTL 系统、窄窗口、多显示器或 macOS 上复验；未做与真实 WinUI 运行的并排对照。

## 验证

无窗口单测位于 [`src/controls/layout_panel.rs`](../../src/controls/layout_panel.rs) 的 `tests` 模块，运行：

```sh
cargo test --locked -p fluent-nsh --lib controls::layout_panel::tests::
```

二十七项测试全部断言挂载与每次响应式更新后没有 `LayoutAnimation`、`Animation` 或 `AnimationBindings` 项：

1. `settings_defaults_and_helpers_follow_winui`：全部默认值（`layout = None`、四边零内边距 / 描边 / 圆角、无描边 / 背景）；`layout` / `layout_prop` / `clear_layout`、`padding_all`、`border_brush`、`border_thickness_all`、`corner_radius_all`、`background` 链式设置；`LayoutPanelLayout` 指针相等与 `From<StackLayout>` / `From<UniformGridLayout>` 转换；`LayoutPanelBuilder::new()`。
2. `null_layout_overlaps_all_children_in_the_full_inner_rectangle`：空布局下两个 100 高子元素都测量于内部可用尺寸并重叠在完整内部矩形 `(0, 0, 400, 400)`。
3. `padding_and_border_offset_the_child_slot_without_a_layout`：400 × 400 面板、`BorderThickness (5, 10, 15, 20)` 与 `Padding (2, 4, 6, 8)` 下空布局子元素槽位于 `(7, 14, 372, 358)`（官方测试数值）。
4. `stack_layout_slots_are_offset_by_padding_and_border`：同一非对称内边距 / 描边下的纵向 `StackLayout` 把两个 50 高子元素排在 `(7, 14, 372, 50)` 与 `(7, 64, 372, 50)`（官方测试数值）。
5. `changing_the_layout_reactively_switches_slots_without_animation`：按钮在纵向 `StackLayout` 与 `100 × 100` `UniformGridLayout` 间切换，子元素从 `(0, 0, 400, 100)` / `(0, 100, 400, 100)` 变为 `(0, 0, 100, 100)` / `(100, 0, 100, 100)` 并切回，全程无动画项。
6. `custom_non_virtualizing_layout_matches_winui_integration_test`：自定义求和高度 / 最大宽度布局在 400 × 400 面板内把两个 100 高子元素排在 `(0, 0, 400, 100)` 与 `(0, 100, 400, 100)`，对应官方 `LayoutPanel_CustomLayout`。
7. `gallery_featured_tile_layout_matches_the_official_sample`：560 × 520 面板、内宽 534、列宽 263；首个 96 高子元素 `(13, 13, 534, 96)`；行槽与子元素帧依次验证第二 `(13, 127, 263, 72)`、第三 `(284, 117, 263, 92)`、第四 / 第五行槽 `y = 217`（第五居中帧 `(284, 225, 263, 64)`）、第六 / 第七行槽 `y = 305`（第七居中帧 `(284, 315, 263, 68)`）、第八 / 第九行槽 `y = 401`（槽高 96）。
8. `featured_tile_layout_falls_back_to_520_when_width_is_unbounded`：`FeaturedTileLayout` 直接以 `∞ × ∞` 测量返回 `520 × 0`，排列 `520 × 100` 返回 `520 × 100`。
9. `uniform_grid_default_horizontal_layout_places_items_in_rows`：400 × 300、100 × 50 条目、列距 10 / 行距 20 下三个子元素位于 `(0, 0)` / `(110, 0)` / `(220, 0)`。
10. `uniform_grid_justification_distributes_remaining_minor_space`：同一行剩余空间按 `Start` / `Center` / `End` / `SpaceAround` / `SpaceBetween` / `SpaceEvenly` 分配后的子元素坐标与宽度。
11. `uniform_grid_stretch_fill_and_uniform_follow_winui_extra_pixel_math`：`Fill` 与 `Uniform` 的额外像素分配、次轴 / 主轴尺寸增长与对齐坐标复现上游截断运算。
12. `uniform_grid_auto_item_size_uses_the_first_childs_desired_size`：`min_item_width` / `min_item_height` 为 `NaN` 时自动条目尺寸取首个被测量的子元素期望尺寸，后续子元素排入相同尺寸的槽。
13. `uniform_grid_maximum_rows_or_columns_limits_items_per_line`：`maximum_rows_or_columns` 为正值时限制每行条目数，`0` 按 `1` 处理，负值不限行。
14. `uniform_grid_vertical_orientation_flows_top_to_bottom_before_wrapping`：`Vertical` 方向按列从上到下流、再向右换列，行 / 列间距映射与 `Horizontal` 相反。
15. `stack_layout_orientation_and_spacing_reflow_without_animation`：响应式 `orientation` 与 `spacing` 切换使子元素从纵向列变为横向行并更新间距，全程无动画项。
16. `stack_layout_negative_spacing_overlaps_children_and_reduces_extent`：有限负 `spacing` 让相邻子元素重叠并减少布局范围，`NaN` / 非有限值归 `0`。
17. `horizontal_stack_layout_stretches_the_cross_axis_and_advances_major_axis`：横向 `StackLayout` 沿主轴推进、在有限最终高度下把子元素交叉轴拉伸到面板内部高度，无界轴不拉伸。
18. `reactive_padding_border_background_and_corner_radius_apply_without_animation`：按钮切换内边距、描边宽度 / 颜色、圆角与自适应背景并切换到深色外观，几何、样式和颜色跟随且无动画项。
19. `relaxing_max_width_reflows_the_auto_sized_layout_panel`：响应式 `.max_w` 在 `200` 与 `400` 间变化时，自动尺寸面板与 `UniformGridLayout` 条目按新宽度重新排列并恢复。
20. `relaxing_max_height_grows_the_auto_sized_layout_panel`：响应式 `.max_h` 放宽与收紧时，自动尺寸面板按自然高度增长 / 收缩并重新布局。
21. `a_child_without_an_arrange_slot_is_not_arranged_and_its_cell_is_hidden`：布局只为一个子元素调用 `arrange_child` 时，另一个子元素单元格设为 `display: none`，其帧为 `0 × 0` 且仍保持挂载。
22. `child_self_alignment_is_preserved_inside_layout_slots`：子元素 `.self_center()` / `.self_end()` 产生的 CSS 偏移被保留，面板不再叠加默认居中偏移，无动画项。
23. `clearing_and_restoring_the_layout_reacts_without_animation`：`clear_layout()` 切到空布局重叠排列，再从布局属性恢复原布局并回到原槽位，全程无动画项。
24. `empty_layouts_report_zero_extent`：空子元素列表的 `StackLayout`、`UniformGridLayout`、自定义布局与空布局期望尺寸为 `0 × 0`（无内边距 / 描边时）。
25. `right_to_left_layout_keeps_physical_slots`：RTL 容器中布局槽仍在物理 `x = 0` 等位置，不镜像。
26. `a_child_size_change_remeasures_and_moves_later_slots`：纵向 `StackLayout` 中第一个子元素显式高度从 20 改为 80 后重新测量，第二个子元素从 `y = 20` 移到 `y = 80`；再缩回 20 后第二个子元素回到 `y = 20`，全程无动画项、无布局振荡。
27. `child_element_refs_and_layout_listeners_are_preserved`：子元素自带的 `ElementRef` 在挂载后仍能取到自身节点，子元素原有的 `on_layout` 监听仍被调用，同时面板仍正确完成 `StackLayout` 槽位与居中偏移。

独立样张 [`showcase/src/bin/layout_panel.rs`](../../showcase/src/bin/layout_panel.rs) 复刻 Gallery LayoutPanel 样例：560 DIP 宽面板（`MaxWidth = 560`、`Stretch`），Card 描边 `palette.section_border`、1 DIP 边框、4 DIP 圆角、12 DIP 内边距，九个 `Border` 子元素高度 96 / 72 / 92 / 80 / 64 / 88 / 68 / 76 / 96（首个强调色填充 `palette.accent_fill`、Padding 16、`Featured item` BodyStrong 与说明文字；其余 `palette.control_fill`、Padding 12、4 圆角与标签 Second..Ninth）；样张内实现 `FeaturedTileLayout`（`Spacing: Prop<f32>`，由滑块响应式驱动），Layout 单选组（`Featured tile` 默认 / `Vertical stack`）切换自定义布局与纵向 `StackLayout`，Spacing 滑块范围 0..24、步长 2、刻度 2、默认 8。通过 `cargo build --locked -p fluent-nsh-showcase --bin layout_panel` 只构建这一个样张。

原生探针 [`scripts/windows/smoke_layout_panel.py`](../../scripts/windows/smoke_layout_panel.py) 在私有隐藏桌面（`hidden_desktop`）上运行样张，以投递窗口消息点击单选组与滑块、通过 UI Automation 读取选中状态 / 滑块范围 / 文本边界、PrintWindow 截图取色，不占用鼠标、不聚焦或激活窗口；`light`、`dark`、`high-contrast-preview` 三个用例全部通过，验证：

- 默认 `Featured tile` 选中、`Vertical stack` 未选中；Spacing 滑块范围 `0..24`、默认值 `8`；九个 `Border` 相对强调色首块的 DIP 几何为 `(0, 0, 534, 96)`、`(0, 114, 263, 72)`、`(271, 104, 263, 92)`、`(0, 204, 263, 80)`、`(271, 212, 263, 64)`、`(0, 292, 263, 88)`、`(271, 302, 263, 68)`、`(0, 398, 263, 76)`、`(271, 388, 263, 96)`（容差 2.5 DIP）；文本节点 `Featured item`、`The first child spans the available width.`、`Second` … `Ninth (taller)` 存在，非首个子元素的文本左边界与垂直中心落在对应槽位内（容差 4 DIP），首块两段文字在 16 DIP 内边距之内。
- 点击 `Vertical stack` 后单选状态切换，子元素改为整行宽 534 DIP 纵向堆叠，前四块几何为 `(0, 0, 534, 96)`、`(0, 104, 534, 72)`、`(0, 184, 534, 92)`、`(0, 284, 534, 80)`，可见文本位置对应。
- Spacing 调到 24 后，`StackLayout` 前四块变为 `(0, 0, 534, 96)`、`(0, 120, 534, 72)`、`(0, 216, 534, 92)`、`(0, 332, 534, 80)`；切回 `Featured tile` 后列宽变为 255 DIP、列间距 24，九块几何为 `(0, 0, 534, 96)`、`(0, 130, 255, 72)`、`(279, 120, 255, 92)`、`(0, 236, 255, 80)`、`(279, 244, 255, 64)`、`(0, 340, 255, 88)`、`(279, 350, 255, 68)`、`(0, 462, 255, 76)`、`(279, 452, 255, 96)`。
- Spacing 恢复到 8 后几何与默认状态一致；每种主题的页面画布颜色与主题一致（浅色 `(243, 243, 243)`、深色 `(32, 32, 32)`、高对比度预览 `(0, 0, 0)`），强调色块颜色分别为浅色 `(0, 103, 192)`、深色 `(76, 194, 255)`、高对比度预览 `(255, 255, 0)`；高对比度预览下 `ControlFillColorDefaultBrush` 与页面同为黑色，非强调色子元素的槽位由 UI Automation 文本边界核对。截图保存在 `target/layout_panel-smoke/<case>/<theme>-{featured,stack,featured-spacing-24,gallery}.png`。
- 切换 Layout、调整 Spacing 后只等待布局稳定到最终几何，没有过渡帧或延迟。

完整命令结果与未验证项见 [Windows 验证记录](../validation-windows.md#layoutpanel)。

## 相关

- [StackPanel](stack-panel.md)：单线堆叠的 Panel，同样无模板、无动画。
- [VariableSizedWrapGrid](variable-sized-wrap-grid.md)：瓦片换行的 Panel，同样用隐藏 sizer + 绝对单元格 + `watch_measure` 收敛。
- [Grid](grid.md)：CSS grid 轨道面板，提供 `Padding` / 描边 / 圆角 / 背景与无动画。
- [Canvas](canvas.md)：绝对定位的 Panel，同样无模板、无动画。
- [Border](border.md)：装饰容器，样张用它承载每个子元素的外观与文本。
- [WinUI 样式规范](../winui-style-guide.md)：控件几何与基准。
