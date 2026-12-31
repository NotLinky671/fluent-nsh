# RelativePanel

按相对约束布局的面板。WinUI 里这是 `Microsoft.UI.Xaml.Controls.RelativePanel`，本库对应 `fluent_relative_panel`：每个子元素带一个名字，用 `RightOf` / `LeftOf` / `Above` / `Below`、`AlignLeftWith` / `AlignTopWith` / `AlignRightWith` / `AlignBottomWith`、`AlignHorizontalCenterWith` / `AlignVerticalCenterWith` 以及对应的 `…WithPanel` 约束相对兄弟元素或面板边缘定位；面板自身可设置 `Padding`、`BorderBrush`、`BorderThickness`、`CornerRadius` 与 `Background`。它继承 `Panel` 而不是 `Control`，没有模板、视觉状态、焦点、键盘处理或动画。

实现位于 [`src/controls/relative_panel.rs`](../../src/controls/relative_panel.rs)，独立样张是 [`showcase/src/bin/relative_panel.rs`](../../showcase/src/bin/relative_panel.rs)。

## 上游出处

| 项 | 依据 |
| --- | --- |
| 类语义、`RelativePanel` 继承 `Panel`、没有模板 / 视觉状态 / 动画 | [RelativePanel 类](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.relativepanel?view=windows-app-sdk-2.0) · [`RelativePanel.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/core/core/elements/RelativePanel.cpp) |
| 附加属性 `RightOf` / `LeftOf` / `Above` / `Below` / `AlignLeftWith` / `AlignTopWith` / `AlignRightWith` / `AlignBottomWith` / `AlignHorizontalCenterWith` / `AlignVerticalCenterWith`，默认 `null` | [RelativePanel.RightOf](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.relativepanel.rightof?view=windows-app-sdk-2.0) · [RelativePanel.LeftOf](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.relativepanel.leftof?view=windows-app-sdk-2.0) · [RelativePanel.Above](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.relativepanel.above?view=windows-app-sdk-2.0) · [RelativePanel.Below](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.relativepanel.below?view=windows-app-sdk-2.0) · [RelativePanel.AlignLeftWith](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.relativepanel.alignleftwith?view=windows-app-sdk-2.0) · [RelativePanel.AlignTopWith](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.relativepanel.aligntopwith?view=windows-app-sdk-2.0) · [RelativePanel.AlignRightWith](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.relativepanel.alignrightwith?view=windows-app-sdk-2.0) · [RelativePanel.AlignBottomWith](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.relativepanel.alignbottomwith?view=windows-app-sdk-2.0) · [RelativePanel.AlignHorizontalCenterWith](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.relativepanel.alignhorizontalcenterwith?view=windows-app-sdk-2.0) · [RelativePanel.AlignVerticalCenterWith](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.relativepanel.alignverticalcenterwith?view=windows-app-sdk-2.0) |
| 面板对齐附加属性 `AlignLeftWithPanel` / `AlignTopWithPanel` / `AlignRightWithPanel` / `AlignBottomWithPanel` / `AlignHorizontalCenterWithPanel` / `AlignVerticalCenterWithPanel`，默认 `false` | [RelativePanel.AlignLeftWithPanel](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.relativepanel.alignleftwithpanel?view=windows-app-sdk-2.0) · [RelativePanel.AlignTopWithPanel](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.relativepanel.aligntopwithpanel?view=windows-app-sdk-2.0) · [RelativePanel.AlignRightWithPanel](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.relativepanel.alignrightwithpanel?view=windows-app-sdk-2.0) · [RelativePanel.AlignBottomWithPanel](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.relativepanel.alignbottomwithpanel?view=windows-app-sdk-2.0) · [RelativePanel.AlignHorizontalCenterWithPanel](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.relativepanel.alignhorizontalcenterwithpanel?view=windows-app-sdk-2.0) · [RelativePanel.AlignVerticalCenterWithPanel](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.relativepanel.alignverticalcenterwithpanel?view=windows-app-sdk-2.0) |
| 自身外观属性：`Padding`、`BorderBrush`（默认 `null`）、`BorderThickness`（默认 `0`）、`CornerRadius`（默认 `0`）、`Background`（默认 `null`） | [Panel](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.panel?view=windows-app-sdk-2.0) · [`Border.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/core/core/elements/Border.cpp) |
| 图算法：依赖图、循环依赖检查、`CalculateDesiredSize`、水平 / 垂直 `CalculateMeasureRect` 与 `CalculateArrangeRect`、按 `MeasureRect` 测量并排列子元素 | [`RPGraph.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/core/core/elements/RPGraph.cpp) · [`RPGraph.h`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/core/inc/RPGraph.h) · [`RPNode.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/core/core/elements/RPNode.cpp) |
| 样例：300 DIP 宽 RelativePanel、四个 50 × 50 矩形（Red 默认；Blue `Margin="8,0,0,0"` + `RightOf` Red；Green `AlignRightWithPanel`；Yellow `Margin="0,8,0,0"` + `AlignHorizontalCenterWith` Green + `Below` Green） | [WinUI Gallery `RelativePanelPage.xaml`](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/RelativePanel/RelativePanelPage.xaml) |

WinUI 的 `RPGraph` 为每个子元素建立水平 / 垂直两个方向的依赖节点（`LeftOf`、`Above`、`RightOf`、`Below`、各 `Align*With` 与面板锚点），按固定顺序深度优先测量并计算 measure rect 与 arrange rect，再由 `CalculateDesiredSize` 标记叶子并沿链累加正反两个方向的期望尺寸；本库的求解器是这两个源文件的按轴通用移植，见[布局与渲染语义](#布局与渲染语义)。

WinUI `RelativePanel` 没有 `ZIndex` 附加属性；本库在 [`RelativeConstraints::z_index`](#relativeconstraints) 上提供与 `Canvas.ZIndex` / `UIElement.ZIndex` 等价的扩展，默认 `0`，范围夹到 `±1,000,000`。

## 入口与参数

```rust
fluent_relative_panel(
    settings: RelativePanelSettings,
    children: impl FnOnce(RelativePanelBuilder) -> RelativePanelBuilder,
) -> impl Styled + Accessible
```

`children` 按声明顺序通过 `RelativePanelBuilder` 添加带名字的子元素。返回元素实现 `Accessible`（父 trait 为 `Element`）与 `Styled`，可以继续设置 `.w(...)`、`.h(...)`、`.label(...)`、外边距或透明度。子元素需要实现 `Element + Styled`（本库控件和 NSH 视图链都满足）。

### `RelativePanelSettings`

| 字段 | 类型 | 链式方法 | 默认 | 响应式 |
| --- | --- | --- | --- | --- |
| `padding` | `Prop<Edges<f32>>` | `padding(..)`、`padding_all(..)` | 四边 `0` | 是 |
| `border_brush` | `Option<Prop<AdaptiveColor>>` | `border_brush(..)` | `None`（`BorderBrush = null`，不绘制） | 是，随浅 / 深 / 高对比度自适应 |
| `border_thickness` | `Prop<Edges<f32>>` | `border_thickness(..)`、`border_thickness_all(..)` | 四边 `0` | 是 |
| `corner_radius` | `Prop<Corners<f32>>` | `corner_radius(..)`、`corner_radius_all(..)` | 四角 `0` | 是 |
| `background` | `Option<Prop<AdaptiveColor>>` | `background(..)` | `None`（`Background = null`，不绘制） | 是，随浅 / 深 / 高对比度自适应 |

`padding` / `border_thickness` / `corner_radius` 的非有限值与负值按 `0` 处理（NSH 的 padding、描边与圆角不接受负值）。`border_brush` 为 `None` 时描边色用透明色，但 `border_thickness` 仍占布局空间，与 WinUI `BorderBrush = null` 相同。

### `RelativeConstraints`

每个子元素携带一个 `RelativeConstraints::new()`，字段与链式方法一一对应；除 `z_index` 外都默认未设置。

| 字段 | 类型 | 链式方法 | 默认 | 响应式 |
| --- | --- | --- | --- | --- |
| `left_of` | `Prop<Option<SharedString>>` | `left_of(name)` | `None` | 是 |
| `above` | `Prop<Option<SharedString>>` | `above(name)` | `None` | 是 |
| `right_of` | `Prop<Option<SharedString>>` | `right_of(name)` | `None` | 是 |
| `below` | `Prop<Option<SharedString>>` | `below(name)` | `None` | 是 |
| `align_left_with` | `Prop<Option<SharedString>>` | `align_left_with(name)` | `None` | 是 |
| `align_top_with` | `Prop<Option<SharedString>>` | `align_top_with(name)` | `None` | 是 |
| `align_right_with` | `Prop<Option<SharedString>>` | `align_right_with(name)` | `None` | 是 |
| `align_bottom_with` | `Prop<Option<SharedString>>` | `align_bottom_with(name)` | `None` | 是 |
| `align_horizontal_center_with` | `Prop<Option<SharedString>>` | `align_horizontal_center_with(name)` | `None` | 是 |
| `align_vertical_center_with` | `Prop<Option<SharedString>>` | `align_vertical_center_with(name)` | `None` | 是 |
| `align_left_with_panel` | `Prop<bool>` | `align_left_with_panel(bool)` | `false` | 是 |
| `align_top_with_panel` | `Prop<bool>` | `align_top_with_panel(bool)` | `false` | 是 |
| `align_right_with_panel` | `Prop<bool>` | `align_right_with_panel(bool)` | `false` | 是 |
| `align_bottom_with_panel` | `Prop<bool>` | `align_bottom_with_panel(bool)` | `false` | 是 |
| `align_horizontal_center_with_panel` | `Prop<bool>` | `align_horizontal_center_with_panel(bool)` | `false` | 是 |
| `align_vertical_center_with_panel` | `Prop<bool>` | `align_vertical_center_with_panel(bool)` | `false` | 是 |
| `z_index` | `Prop<i32>` | `z_index(i32)` | `0` | 是，夹到 `±1,000,000` |

名字约束接收 `impl Into<Prop<Option<SharedString>>>`（`None`、`"name"`、可选字符串信号或 `Prop`），面板对齐接收 `impl Into<Prop<bool>>`。名字解析规则见[布局与渲染语义](#布局与渲染语义)。

### `RelativePanelBuilder`

| 方法 | 作用 |
| --- | --- |
| `new()` | 空的子元素列表 |
| `child(name, element)` | 以名字 `name` 添加子元素，约束全默认 |
| `child_with(name, constraints, element)` | 以名字 `name` 与完整 `RelativeConstraints` 添加子元素 |
| 与 `RelativeConstraints` 同名的 17 个链式方法 | 对**最后一个添加的子元素**设置对应约束；必须在 `child` / `child_with` 之后调用 |

```rust
use fluent_nsh::controls::{RelativePanelSettings, fluent_relative_panel};

let panel = fluent_relative_panel(RelativePanelSettings::new(), |panel| {
    panel
        .child("red", red)
        .child("blue", blue.ml(px(8.0)))
        .right_of("red")
        .child("green", green)
        .align_right_with_panel(true)
        .child("yellow", yellow.mt(px(8.0)))
        .align_horizontal_center_with("green")
        .below("green")
})
.w(px(300.0));
```

- 子元素列表与名字在构造时确定，不提供运行时增删子元素或改名 API；需要改变集合时重建面板。约束、`z_index`、内边距、描边、圆角与背景可以只改信号。
- 子元素自身的尺寸、对齐、外边距和样式由调用方决定；`RelativePanel` 只决定每个子元素外层槽位的位置与尺寸。`Margin` 由子元素自己的外边距（如 `.ml(...)` / `.mt(...)`）表达，并体现在子元素的期望尺寸里，因此 Gallery 的 Blue / Yellow 槽位从 Red / Green 边线起算、视觉帧再偏移 8 DIP。

## 布局与渲染语义

- **图求解**：每个子元素在水平、垂直两轴各有一个 `AxisConstraints`：起点锚（`AlignLeftWithPanel` / `AlignLeftWith` / 水平中心 / `RightOf`）、终点锚（`AlignRightWithPanel` / `AlignRightWith` / 水平中心 / `LeftOf`）。单侧锚定按 `desired` 放置（起点、终点或居中），两侧都锚定（含面板两侧或与兄弟元素两侧）时槽位拉伸到 measure rect 全宽；不等高 / 不等宽的情况下只锚定一侧时槽位取子元素期望尺寸，超过 measure rect 时由 measure rect 裁剪。
- **测量与排列**：`solve_slots` 与 WinUI `RPGraph::MeasureNode` / `CalculateMeasureRect*` / `CalculateArrangeRect*` 一致：按 `position_before`、`position_after`、`start_with`、`end_with`、`center_with` 的深度优先顺序计算每个节点的 measure rect 与 arrange rect；期望尺寸不足时用子元素的期望尺寸；单侧终点锚定从 measure rect 末尾向前回退，居中锚定按中心对齐。
- **期望尺寸**：`calculate_desired` 移植 `RPGraph::CalculateDesiredSize`：把不是其他节点依赖目标的节点标为叶子，再在正、反两个方向累加偏移与期望尺寸，取最大跨度；它只依赖子元素期望尺寸与约束，不依赖可用尺寸。共享依赖的子图会按节点缓存正 / 反向遍历对应的 min/max 变换，再以常量时间应用到各条依赖链，避免指数级重复递归；含面板居中且无兄弟居中的分支仍走与 WinUI 同构的逐节点遍历，并按键 `(节点, 方向, 位置, 累加器, 封顶标志)` 缓存该遍历的状态转移，避免相同子问题重复计算，保持结果一致。若不同宽度的居中共享链使 WinUI 递归累加的期望跨度反复倍增，超过所有子元素期望尺寸之和的两倍（非重复遍历在面板居中时最多覆盖这一范围），则回退为该合并期望尺寸（`f64` 求和并夹到 `f32` 上限），既不产生异常巨大的布局尺寸，也避免非有限值使面板归零。面板期望尺寸为子元素图期望尺寸加 `padding` 与 `border_thickness`，由隐藏的流内尺寸占位（不可见、不绘制、不命中）撑开自动尺寸的根视图。
- **可用尺寸与自动轴**：面板通过测量自身外框尺寸判断每个轴是否受外部约束。外框尺寸与“求解出的期望尺寸 + 内边距 + 描边”不同（显式 `.w(...)` / `.h(...)` 或父容器拉伸）时，该轴是受约束轴，求解与子元素共同受实际可用空间限制；相等时该轴视为自动尺寸，子元素按求解出的期望尺寸排列，但不再用 measure rect 夹取子元素，因此换行文本等内容可以撑大面板。这是 NSH 单次 CSS 布局下对 WinUI 先测后排的近似，差异见[已知偏差](#已知偏差)。
- **单侧锚定与定宽**：受约束轴上非拉伸槽位的宽度写成确定的 `min(desired, measure rect width)`，而非 `auto` + `max-width`，因为 NSH 网格在 `auto` 轨道按 `max-content` 测文本时不会在最大宽度处重新换行；高度保持 `auto` + `max-height`，使换行内容能撑开高度并获得正确的期望高度。自动尺寸轴上两侧锚定（含 `AlignLeftWith` + `AlignRightWith` 同一兄弟）求出的拉伸宽度同样保留，使未指定宽度的子元素填满该跨度；未被约束的轴不写宽度 / 高度上限。
- **换行文本**：放在受约束面板里时，位于兄弟一侧（如 `RightOf` 70 DIP 元素）的换行文本按 measure rect 剩余宽度换行，文本高度驱动面板自动高度；见单测 `wrapping_text_is_constrained_by_the_measure_rect_and_grows_the_panel`。受约束轴上的槽位是 `flex_col` 容器（横轴拉伸自动宽度子元素）；垂直拉伸的槽位使用单格 `1fr / 1fr` 网格，让无显式高度的子元素在 WinUI `Arrange` 语义下同时填满槽位宽高（如 `AlignTopWithPanel` + `AlignBottomWithPanel`）。
- **裁剪**：每个槽位设置 `overflow: hidden`，根视图同样 `overflow: hidden`，把超出槽位 / 面板的内容裁到 arranged rect（对应 WinUI 的布局裁剪）。裁剪为矩形，不随 `corner_radius` 圆角变化。
- **外观**：`background` 为空时不绘制；`border_brush` 同时应用到四边，`background` / `border_brush` 使用 `AdaptiveColor` 跟随浅色、深色与高对比度外观解析；`corner_radius` 同时作用于背景与边框。`padding` 与 `border_thickness` 把子元素整体内缩（子元素槽位原点加 `border + padding`），负原点按 WinUI 的 `max(arrange + origin, 0)` 语义收在内容区原点（不越过面板内边）。绘制顺序由 `z_index` 控制：数值越大越靠上（越先命中），同值保持声明顺序，负值位于默认 `0` 层之下。
- **响应式**：约束、`z_index`、`padding`、描边、圆角、背景和子元素尺寸变化都通过信号 / `Prop` 订阅后重新求解；布局由多轮提交收敛（每次提交测量槽位、刷新子元素期望尺寸与面板外框，再重算图），不使用过渡或动画。
- **嵌套与坐标**：RelativePanel 可以作为另一个 RelativePanel 或其他容器的子元素，内部面板拥有自己的可用尺寸，子元素坐标相对内部面板内容区；挂载树中每个子元素位于其绝对定位槽位内，槽位再位于内容层内，排障时子元素帧等于槽位位置加子元素自身位置。
- **RTL**：约束使用物理左 / 右与上 / 下坐标，`LayoutDirection::Rtl` 下不镜像左右，与 WinUI 的物理坐标语义一致；面板内部网格 / 槽位不按逻辑方向翻转。

名字解析与循环：

- 约束里的名字按声明顺序匹配**第一个名字相同的子元素**；空字符串、找不到的名字、指向自身以及被忽略的约束按未设置处理，不抛异常。
- 依赖图按固定边顺序 `[LeftOf, Above, RightOf, Below, AlignLeftWith, AlignTopWith, AlignRightWith, AlignBottomWith, AlignHorizontalCenterWith, AlignVerticalCenterWith]` 深度优先后序遍历；发现指向灰色节点的回边时清除该边（把冲突约束当作未设置），让剩余约束照常布局。WinUI 在同样输入下会抛出 `ArgumentException` / 运行时错误，本库选择宽容处理并留有测试。

## 无障碍

RelativePanel 是布局面板，本身不提供 UIA 角色、焦点、键盘操作或 Tab 停靠点；子元素保留各自的无障碍语义、焦点顺序与交互。返回元素实现 `Accessible`，调用方可用 `.label(...)` 给整个面板命名，也可给子元素设置标签。每个子元素外层多一个无标签槽位 `view`（内部裁剪容器），逻辑 / 无障碍树中每个子元素多一层节点；内层隐藏尺寸占位同样没有标签并在树中多一个节点。原生 UIA 树未在真实窗口中核验，见[已知偏差](#已知偏差)与[验证](#验证)。

## 动效

**RelativePanel 没有官方动效。** 它是 `Panel` 而非 `Control`，没有 `ControlTemplate`、`VisualStateGroup`、`Storyboard`、`ThemeTransition`、`AnimatedIcon` 或 Composition 关键帧。上游 [`RelativePanel.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/core/core/elements/RelativePanel.cpp)、[`RPGraph.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/core/core/elements/RPGraph.cpp)、[`RPNode.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/core/core/elements/RPNode.cpp)、`RPGraph.h` 中没有 `Storyboard` / `Transition` / `Animation` / `VisualState` / `Composition` 引用；官方 Gallery 样例 `RelativePanelPage.xaml` 也没有过渡或动画。附加属性、`Padding`、描边、圆角、背景、`z_index` 与约束变化都即时落到新布局或新外观。

本库不添加淡入、移动补间或隐式过渡。约束 / `z_index`、外观属性、子元素尺寸和换行内容的响应式变化在下一次提交直接求解到新位置、新尺寸、新顺序或新颜色；减少动效开关不会改变行为，因为本来就没有动画分支。无窗口测试在首次挂载与响应式更新（含按钮按压触发的约束 / `z_index` 变化、嵌套面板、换行文本撑高、外观切换）后检查 `MountBatch`，断言没有 `LayoutAnimation`、`Animation` 或 `AnimationBindings` 项（`!tree.animated`）。

按用户不启动窗口、不占用鼠标和窗口的要求，本轮没有在原生窗口上逐帧采样 RelativePanel 变化；验证方式与未验证项见[验证记录](../validation-windows.md#relativepanel)。

## 已知偏差

- **非法与循环约束**：WinUI 在名字不存在、约束自引用或形成循环时抛出异常；本库把名字不存在 / 空名 / 自引用当作未设置，按固定边顺序清除循环中的回边，剩余约束继续布局。单测 `unknown_self_and_cyclic_constraints_are_ignored_without_failing_layout` 固定了这些输入的结果。
- **可用尺寸是面板外框而非父容器测量约束**：WinUI `MeasureOverride` 接收父容器给出的 `availableSize`；本库的可用轴判定来自面板自身测量出的外框与求解期望尺寸是否相等。自动尺寸的 RelativePanel 嵌套在有限父容器中时不会读取父容器的可用宽度 / 高度（与 Grid / Canvas 的 NSH 布局限制相同），而是按内容期望尺寸布局；要使用父容器空间或触发换行拉伸，请显式设置面板尺寸或让父容器拉伸它（例如 `.w_full()` / `.h_full()` 或固定宽高）。当面板外框恰好等于求解期望尺寸时按自动轴处理，此时不会把子元素夹到面板边界。
- **期望尺寸倍增回退**：宽度不同的居中共享依赖链在 WinUI 的递归累加中会把跨度反复倍增，在 `f32` 溢出之前就可能达到异常巨大的数值；当结果超过所有子元素期望尺寸之和的两倍时，本库回退为该合并期望尺寸，而不是保留指数级尺寸或把面板宽度归零，因此这类冲突约束的期望尺寸与 WinUI 的倍增结果不同。单测 `centered_shared_chain_stays_within_combined_extent` 与 `varied_width_centered_shared_chain_keeps_a_finite_panel` 固定这一边界与可见性。
- **求解是跨提交的反馈**：WinUI 在一个 `MeasureOverride` / `ArrangeOverride` 内同步测完并排完；本库依赖 NSH 测量回调与提交轮次，子元素尺寸、换行、面板外框与约束变化要通过多轮提交收敛。NSH 提交同步最多 8 轮，极端深的依赖链或尺寸反复依赖可能留有一轮延迟，未在真实窗口中验证超过同步轮数的行为。
- **拉伸轴上的期望尺寸**：两侧锚定拉伸的子元素在槽位内被拉伸后，其自身期望尺寸沿用拉伸前或上一次自然测量的值，用于面板期望尺寸与兄弟定位，不参与拉伸槽位大小；WinUI 在每次测量中按新槽位重新测量子元素。
- **槽位布局方式**：水平 / 垂直均非拉伸的槽位用 `flex_col` 承载，垂直拉伸槽位用单格网格；槽位布局在面板构造时按初始约束选择。之后响应式地把某子元素改为垂直拉伸（如通过 `Prop<bool>` 打开 `align_top_with_panel` / `align_bottom_with_panel`）时，槽位固定高度会生效，但自动高度子元素不会像初始即垂直拉伸那样拉满，而是停在槽位起点。需要动态切换垂直拉伸时，请重建面板或给子元素显式高度。
- **定尺寸子元素在拉伸槽位中的对齐**：WinUI 默认 `HorizontalAlignment` / `VerticalAlignment` 为 `Stretch`，当子元素显式设置宽 / 高小于拉伸槽位时会居中；本库把定尺寸子元素排在槽位起点（与 Grid 的偏差相同）。自动尺寸子元素在水平方向拉伸填满槽位（纵向见上条）。
- **裁剪范围与时机**：WinUI 只在期望尺寸超过布局槽、或子元素期望尺寸超过槽位时施加布局裁剪；本库为每个槽位固定 `overflow: hidden` 并把根视图设为 `overflow: hidden`，因此始终把子元素裁到槽位、把内容裁到面板边界，负外边距、变换或故意越出的内容也会被裁掉。裁剪为矩形，不随 `corner_radius` 圆角变化。
- **`z_index` 扩展与背景绘制**：WinUI `RelativePanel` 没有 `ZIndex` 附加属性；本库提供 `RelativeConstraints::z_index`，语义对标 `Canvas.ZIndex` / `UIElement.ZIndex`（夹到 `±1,000,000`，同值保持声明顺序）。背景绘制沿用 NSH 的 `border-box` 方式，未能像 WinUI `BackgroundSizing = InnerBorderEdge` 那样内缩到描边内沿，描边半透明时背景会延伸到描边区域（与 Grid 相同）。
- **长度与索引清洗**：负值、`NaN`、`±∞` 的 `padding` / `border_thickness` / `corner_radius` 按 `0` 处理；负 `z_index` 允许并位于默认层下，超出范围夹到边界；不抛异常。
- **子元素列表与名字不可变**：子元素集合、名字与初始约束在构造时确定，没有运行时增删或改名 API；约束值、`z_index`、外观属性和子元素内部状态是响应式的。
- **原生层未核验**：按用户要求未启动原生窗口或探针，因此未在原生 UIA 树、DPI / 文本缩放、真实高对比度、触摸、RTL 系统、窄窗口与 macOS 上复验 RelativePanel；这些项目仍是待验证项。未与真实 WinUI 3 窗口逐例对照求解器在高 DPI 取整下的像素结果。

## 验证

无窗口单测位于 [`src/controls/relative_panel.rs`](../../src/controls/relative_panel.rs) 的 `tests` 模块，运行：

```sh
cargo test -p fluent-nsh --lib relative_panel::tests:: --locked
```

十八项测试覆盖：

1. `solver_gallery_slots_match_winui_measure_and_arrange`：Gallery 约束直接求解：期望尺寸均为 `108`；300 DIP 宽水平槽位原点 / 上限为 `0/300`、`50/250`、`250/300`、`250/50`；108 DIP 高垂直槽位与无限可用宽度退化为未约束槽位。
2. `solver_anchors_center_and_stretch`：单侧起点 / 两端锚定拉伸 / 单侧终点 / 面板居中 / 兄弟居中及可用尺寸为 `0` 等边界槽位。
3. `settings_and_constraints_defaults_and_setters_follow_winui`：默认值（全 `None` / `false` / `0` / 零长度）、全部链式设置方法、`z_index` 夹取、`SharedString` 约束以及 builder 对最后一个子元素的链式设置。
4. `gallery_sample_matches_winui_gallery`：Gallery 样例在 300 DIP 宽面板中的面板 `300 × 108`、Red `(0,0,50,50)`、Blue 视觉帧 `(58,0,50,50)`（槽位从 `50` 起 8 DIP 外边距）、Green `(250,0,50,50)`、Yellow `(250,58,50,50)`，根视图裁剪与无动画项。
5. `anchors_align_and_stretch_match_winui`：`Below` / `Above` / `RightOf` / `LeftOf` 的边线相接、兄弟 `AlignLeftWith` + `AlignRightWith` 拉伸、兄弟水平居中、面板水平 / 垂直居中、`RightOf` + `AlignRightWithPanel` 水平拉伸以及 `AlignTopWithPanel` + `AlignBottomWithPanel` 垂直拉伸到 120 DIP。
6. `auto_size_follows_the_solved_desired_size_plus_padding_and_border`：自动尺寸面板报告 `122 × 72`（内容期望 `110 × 60` + 四边 4 DIP 内边距与 2 DIP 描边），子元素按内缩偏移排列。
7. `appearance_props_paint_and_inset_children_and_follow_appearance`：非对称内边距、描边、四角不同圆角与背景的样式值；子元素左上内缩 `border + padding`；面板高度含内边距 / 描边；切换深色外观后背景与描边颜色跟随且无动画。
8. `nested_relative_panels_lay_out_independently`：嵌套 RelativePanel 的独立求解与坐标。
9. `reactive_constraints_and_z_index_update_without_animation`：按压按钮后 `right_of` 由 `None` 变为 `"a"`、`z_index` 由 `0` 变 `2`，子元素移到 `(40,0,30,20)` 且槽位在内容层顺序由 `["b","a"]` 变为 `["a","b"]`，全程无动画项。
10. `unknown_self_and_cyclic_constraints_are_ignored_without_failing_layout`：未知名字、空名、自引用与循环约束不失败、不产生 NaN，剩余约束照常布局。
11. `wrapping_text_is_constrained_by_the_measure_rect_and_grows_the_panel`：`RightOf` 70 DIP 元素后 120 DIP 宽面板把换行文本限制在 50 DIP 内（文本宽 ≤ 50、高度多行 > 30），面板自动高度等于换行文本高度，无动画项。
12. `right_to_left_keeps_physical_left_and_top`：RTL 方向下 Gallery 约束仍按物理左 / 上坐标排列，不镜像。
13. `transform_summary_matches_literal_accumulation`：共享双边依赖链（2–10 节点）、反向链、面板居中与带位置约束的居中用例在缓存变换与逐节点遍历下结果一致（`10` / `10` / `40` / `80`）。
14. `shared_dependency_chain_solves_without_exponential_retraversal`：36 个节点、每个节点对齐前两个节点的合法无环共享依赖链，期望尺寸结果 `10`，Debug 下求解耗时低于 250 ms（修复前约 1.38 s）。
15. `auto_sized_panel_keeps_double_edge_stretch_width`：自动宽度面板中 A 宽 200，B 位于 A 下方并同时 `AlignLeftWith` / `AlignRightWith` A，面板与 B 宽均为 200（修复前 B 宽 0）。
16. `panel_centered_shared_dependency_chain_solves_in_linear_time`：首元素改为 `AlignHorizontalCenterWithPanel`、其余节点对齐前两个节点的 36 节点共享依赖链，结果 `10`，Debug 下求解耗时低于 250 ms；验证面板居中回退路径的状态缓存不会重新出现指数级遍历。
17. `varied_width_centered_shared_chain_keeps_a_finite_panel`：16 个宽度 `20..35` 的子元素、首元素水平居中、后续与之前两个元素的左右边缘对齐的自动尺寸面板，期望累加溢出时回退为有限宽度 `440`、高度 `10`，所有子元素帧有限且位于面板内，无动画项。
18. `centered_shared_chain_stays_within_combined_extent`：宽度不同的 6–10 节点居中共享链落在合并期望尺寸的两倍以内，不会在 `f32` 溢出之前产生指数级巨大期望尺寸。

样张 [`showcase/src/bin/relative_panel.rs`](../../showcase/src/bin/relative_panel.rs) 复刻 Gallery RelativePanel 示例（300 DIP 面板与 Red / Blue / Green / Yellow 四色块）并通过 `cargo build -p fluent-nsh-showcase --bin relative_panel --locked` 编译；按用户要求未运行原生窗口。完整命令结果与未验证项见 [Windows 验证记录](../validation-windows.md#relativepanel)。

## 相关

- [Canvas](canvas.md)：绝对定位的 Panel，同为无模板、无动画的布局面板。
- [Grid](grid.md)：行列布局 Panel，同样提供 `z_index` 与 `Panel` 外观属性。
- [TextBlock](text-block.md)：RelativePanel 中的换行文本按 measure rect 宽度换行并撑开自动高度。
- [WinUI 样式规范](../winui-style-guide.md)：控件几何与基准。
