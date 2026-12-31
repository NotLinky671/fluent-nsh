# StackPanel

单线堆叠面板。WinUI 里这是 `Microsoft.UI.Xaml.Controls.StackPanel`，本库对应 `fluent_stack_panel`：按 `Orientation` 把子元素排成纵向（默认）或横向的一列，相邻可见子元素之间加入 `Spacing`，并带 `Padding`、`BorderBrush` / `BorderThickness`、`CornerRadius` 与 `Background`。它继承 `Panel` 而不是 `Control`，没有模板、视觉状态、焦点、键盘处理或动画。

实现位于 [`src/controls/stack_panel.rs`](../../src/controls/stack_panel.rs)，独立样张是 [`showcase/src/bin/stack_panel.rs`](../../showcase/src/bin/stack_panel.rs)，原生探针是 [`scripts/windows/smoke_stack_panel.py`](../../scripts/windows/smoke_stack_panel.py)。

## 上游出处

| 项 | 依据 |
| --- | --- |
| 类语义、`Orientation`（默认 `Vertical`）、`Spacing`（默认 `0`，可为负值让子元素重叠） | [StackPanel 类](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.stackpanel?view=windows-app-sdk-2.0) · [StackPanel.Orientation](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.stackpanel.orientation?view=windows-app-sdk-2.0) · [StackPanel.Spacing](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.stackpanel.spacing?view=windows-app-sdk-2.0) · [Orientation](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.orientation?view=windows-app-sdk-2.0) |
| 自身外观属性：`Padding`、`BorderBrush`（默认 `null`）、`BorderThickness`（默认 `0`）、`CornerRadius`（默认 `0`）、`Background`（默认 `null`）、`BackgroundSizing`（默认 `InnerBorderEdge`） | [StackPanel.Padding](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.stackpanel.padding?view=windows-app-sdk-2.0) · [StackPanel.BorderBrush](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.stackpanel.borderbrush?view=windows-app-sdk-2.0) · [StackPanel.BorderThickness](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.stackpanel.borderthickness?view=windows-app-sdk-2.0) · [StackPanel.CornerRadius](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.stackpanel.cornerradius?view=windows-app-sdk-2.0) · [StackPanel.BackgroundSizing](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.stackpanel.backgroundsizing?view=windows-app-sdk-2.0) · [Panel.Background](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.panel.background?view=windows-app-sdk-2.0) |
| 无 `Children` 增删 API、`AreScrollSnapPointsRegular` 与滚动对齐点 | [StackPanel.AreScrollSnapPointsRegular](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.stackpanel.arescrollsnappointsregular?view=windows-app-sdk-2.0) · [StackPanel.GetRegularSnapPoints](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.stackpanel.getregularsnappoints?view=windows-app-sdk-2.0) |
| 测量（主轴无界、`combinedThickness` 扣减）、排列（可见子元素依期望尺寸推进、折叠子元素不占位与间距） | [官方 `StackPanel.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/core/core/elements/StackPanel.cpp) · [`StackPanel.h`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/core/inc/StackPanel.h) · [`StackPanel_Partial.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/core/core/elements/StackPanel_Partial.cpp) |
| 交叉轴在 `Stretch` 下的居中行为（夹带宽度的固定尺寸子元素） | [`StackPanelIntegrationTests.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/tests/Xaml/StackPanel/StackPanelIntegrationTests.cpp) 的 `CanChangeOrientation` |
| 样例：四个 40 × 40 红 / 蓝 / 绿 / 黄矩形、`Horizontal` / `Vertical` Orientation 单选组、0..16 Spacing 滑块（默认 8） | [WinUI Gallery `StackPanelPage.xaml`](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/StackPanel/StackPanelPage.xaml) · [`StackPanelPage.xaml.cs`](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/StackPanel/StackPanelPage.xaml.cs) |

WinUI `StackPanel::MeasureOverride` 计算内部可用尺寸 `(available - combinedThickness)`：纵向把子元素宽度限制为内部宽度、高度无界，横向把高度限制为内部高度、宽度无界；期望尺寸取主轴上所有可见子元素期望尺寸之和、交叉轴最大值，再加 `combinedThickness`，当可见子元素数大于 1 时加 `Spacing × (可见数 - 1)`。`ArrangeOverride` 从内边距 + 描边后的内部矩形起算，每个可见子元素沿主轴按自身期望尺寸推进并追加 `Spacing`，折叠（`Visibility.Collapsed`）的子元素不占尺寸也不占间距。子元素期望尺寸超过布局槽时由布局裁剪裁到面板边界。

## 入口与参数

```rust
fluent_stack_panel(
    settings: StackPanelSettings,
    children: impl FnOnce(StackPanelBuilder) -> StackPanelBuilder,
) -> impl Styled + Accessible
```

`children` 按声明顺序通过 `StackPanelBuilder` 添加子元素。返回元素实现 `Accessible`（其父 trait 为 `Element`）与 `Styled`，可以继续设置 `.w(...)`、`.h(...)`、`.label(...)`、`.min_w(...)` / `.min_h(...)`、外边距或透明度。子元素需要实现 `Element + Styled`（本库控件和 NSH 视图链都满足）。

### `StackPanelOrientation`

| 值 | 含义 |
| --- | --- |
| `StackPanelOrientation::Vertical` | 默认；子元素从上到下，主轴为高度 |
| `StackPanelOrientation::Horizontal` | 子元素从起点到终点（RTL 下从右到左），主轴为宽度 |

### `StackPanelSettings`

| 字段 | 类型 | 链式方法 | 默认 | 响应式 |
| --- | --- | --- | --- | --- |
| `orientation` | `Prop<StackPanelOrientation>` | `orientation(..)`、`horizontal()`、`vertical()` | `Vertical` | 是 |
| `spacing` | `Prop<f32>` | `spacing(..)` | `0`（DIP） | 是 |
| `padding` | `Prop<Edges<f32>>` | `padding(..)`、`padding_all(..)` | 四边 `0` | 是 |
| `border_brush` | `Option<Prop<AdaptiveColor>>` | `border_brush(..)` | `None`（`BorderBrush = null`，不绘制） | 是，随浅 / 深 / 高对比度自适应 |
| `border_thickness` | `Prop<Edges<f32>>` | `border_thickness(..)`、`border_thickness_all(..)` | 四边 `0` | 是 |
| `corner_radius` | `Prop<Corners<f32>>` | `corner_radius(..)`、`corner_radius_all(..)` | 四角 `0` | 是 |
| `background` | `Option<Prop<AdaptiveColor>>` | `background(..)` | `None`（`Background = null`，不绘制） | 是，随浅 / 深 / 高对比度自适应 |

- `spacing` 保留有限负值（使相邻子元素靠拢或重叠，与 WinUI 一致）；`NaN` 与 `±∞` 归 `0`。
- `padding` / `border_thickness` / `corner_radius` 的非有限值与负值按 `0` 处理（NSH 的 padding、描边与圆角不接受负值）。
- `border_thickness` 始终占据布局空间，即使 `border_brush` 为 `None`（与 WinUI `BorderBrush = null` 时描边宽度仍参与布局一致）。
- `orientation` 通过 `state_inline_style` 映射 `flexDirection` 为 `"column"` / `"row"`，因为 NSH 没有响应式的 `flex_row` / `flex_col` 辅助方法；`spacing` 通过 NSH 的 `.gap(...)` 响应式实现。

### `StackPanelBuilder`

| 方法 | 作用 |
| --- | --- |
| `new()` | 空的子元素列表 |
| `child(element)` | 按声明顺序追加一个子元素，并为其设置 `.flex_none()` |

- 子元素列表在构造时确定，不提供运行时增删子元素的集合 API；需要改变列表时重建 StackPanel。`orientation`、`spacing`、`padding`、`border_brush` / `border_thickness`、`corner_radius` 与 `background` 可以只改信号。
- 每个子元素自动获得 `.flex_none()`（`flex: 0 0 auto`），使其在受限面板中保持期望尺寸、不收缩也不扩张；子元素自身另设的 `flex` / 尺寸 / 对齐会叠加在其后。

```rust
use fluent_nsh::controls::{StackPanelSettings, fluent_stack_panel};

let panel = fluent_stack_panel(
    StackPanelSettings::new()
        .vertical()
        .spacing(8.0_f32)
        .padding_all(12.0_f32)
        .background(AdaptiveColor::rgb(0xFFFFFF, 0x202020)),
    |stack| stack.child(first).child(second).child(third),
)
.w(px(240.0));
```

## 布局与渲染语义

- **实测尺寸**：纵向 StackPanel 以内部宽度约束子元素宽度、以无界高度测量子元素；横向反之（以内部高度约束高度、以无界宽度测量宽度）。因此纵向里的 `TextWrapping::Wrap` 文本会按内部宽度折行，横向里的同一文本保持自然单行宽度。期望尺寸为主轴期望之和（可见子元素）加交叉轴最大值，再加 `padding + border` 与 `Spacing × (可见子元素数 - 1)`（仅在可见子元素数大于 1 时）。
- **排列**：纵向从内边距 + 描边后的左上是起点，每个可见子元素沿主轴按自身期望尺寸推进并追加 `Spacing`；横向从起点（RTL 下为右侧起点）向右推进。折叠通过 NSH 的 `.hidden()`（`display: none`）实现，不占尺寸也不产生与相邻子元素的间距。
- **负间距**：`spacing` 为负时相邻子元素相互覆盖，后声明的子元素按正常绘制顺序叠在先声明子元素之上（NSH `gap` 支持负值）。
- **子元素不收缩与裁剪**：WinUI 的子元素在受限 StackPanel 中保持期望尺寸、超出部分按布局裁剪；NSH flex 默认允许收缩，本库给每个子元素加 `.flex_none()` 并给面板根视图加 `overflow_hidden`，因此 200 × 40 的子元素放进 100 × 50 面板时仍保持 200 × 40 并被裁到面板边界，40 × 10 的横向子元素放进 50 × 20 面板时同样保持原尺寸。裁剪为矩形，不随 `corner_radius` 圆角变化。
- **交叉轴对齐**：NSH flex 容器设置 `items-stretch` / `justify-start`，自动尺寸子元素在交叉轴拉伸填满面板内部对应尺寸；显式设置了交叉轴尺寸（如 40 × 40）的子元素在 NSH 中停在交叉轴起点（纵向为左侧，横向为顶部）。要重现 WinUI `Stretch` 下固定尺寸子元素的居中位置，给子元素加 `.self_center()`（样张即如此，交叉轴偏移为 `(200 - 40) / 2 = 80` DIP）。
- **内边距与描边**：`padding` 与 `border_thickness` 共同决定内部区域；`border_brush` 为 `None` 时描边使用透明色，宽度仍占布局空间。`background` / `border_brush` 是 `AdaptiveColor`，跟随浅色、深色与高对比度外观解析。
- **圆角与背景**：`corner_radius` 设置根视图的背景 / 描边圆角（逐角支持）；`background` 绘制在描边下方。空 StackPanel 的期望尺寸等于 `padding + border`（四边各 5 DIP 内边距 + 1 DIP 描边时为 12 × 12）；未设置背景与描边时透明、不绘制。
- **RTL**：父容器 `LayoutDirection::Rtl` 时横向 StackPanel 沿从右到左排列（30 / 70 DIP 宽的两个子元素在 300 DIP 宽面板中位于 `x = 270` 与 `x = 200`）；纵向仍从上到下。
- **嵌套**：StackPanel 可以作为另一个 StackPanel 的子元素；内部面板在其槽内按自身方向与间距排布。
- **响应式**：`orientation`、`spacing`、`padding`、描边、圆角与背景的 `Signal` / `Memo` 变化会在下一次提交直接落到新布局与新样式，无过渡帧。

## 无障碍

StackPanel 是布局面板，本身不提供 UIA 角色、焦点、键盘操作或 Tab 停靠点；子元素保留各自的无障碍语义、焦点顺序与交互。返回元素实现 `Accessible`，调用方可用 `.label(...)` 给整个面板命名，子元素可各自设置标签（样张中的四个矩形分别带 `Red rectangle` 等标签，Orientation 单选组与 Spacing 滑块在 UI Automation 中可定位）。

## 动效

**StackPanel 没有官方动效。** 它是 `Panel` 而非 `Control`，没有 `ControlTemplate`、`VisualStateGroup`、`Storyboard`、`ThemeTransition`、`AnimatedIcon` 或 Composition 关键帧。上游 [`StackPanel.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/core/core/elements/StackPanel.cpp)、[`StackPanel.h`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/core/inc/StackPanel.h)、[`StackPanel_Partial.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/core/core/elements/StackPanel_Partial.cpp) 中没有 `Storyboard` / `Transition` / `Animation` / `VisualState` / `Composition` 引用；官方 Gallery 样例 `StackPanelPage.xaml` / `StackPanelPage.xaml.cs` 也没有过渡，Orientation 单选组直接改 `Control1.Orientation`，Spacing 滑块通过 `{x:Bind}` 直接改 `Spacing`。

本库不添加淡入、移动补间或隐式过渡。`orientation`、`spacing`、`padding`、`border_thickness`、`corner_radius`、`background` / `border_brush` 的变化在下一次提交直接落到新布局、新样式或新颜色；减少动效开关不会改变行为，因为本来就没有动画分支。无窗口测试在首次挂载与响应式更新（含按钮按压触发的方向切换、间距变化与外观切换）后检查 `MountBatch`，断言没有 `LayoutAnimation`、`Animation` 或 `AnimationBindings` 项。

原生探针在私有隐藏桌面上运行，切换 Orientation 与拖动 Spacing 滑块后只等待布局稳定（不采样过渡帧），截图确认最终几何与颜色，见[验证](#验证)与 [Windows 验证记录](../validation-windows.md#stack-panel)。

## 已知偏差

- **`BackgroundSizing` 未实现**：WinUI 默认 `InnerBorderEdge`，背景停在描边内侧；NSH 只支持 `border-box` 背景裁剪，本库背景绘制在描边下方（`OuterBorderEdge` 行为），与 Grid 相同。描边不透明时外观一致；描边半透明或透明时会看到背景延伸到描边区域。
- **裁剪范围与时机**：WinUI 只在内容期望尺寸超过布局槽时施加布局裁剪；本库对面板根视图固定设置 `overflow: hidden`，因此负外边距、变换或故意越出面板的内容也会被裁到面板边界。裁剪为矩形，不随 `corner_radius` 圆角变化。
- **固定尺寸子元素的交叉轴对齐**：WinUI 默认 `HorizontalAlignment` / `VerticalAlignment` 为 `Stretch`，当子元素显式设置尺寸小于面板内部尺寸时，以交叉轴居中或按对齐方式放置；NSH flex 对显式交叉轴尺寸的子元素对齐到起点。需要居中时请给子元素加 `.self_center()`（样张的 40 × 40 矩形已加，因此原生探针测得与 WinUI Gallery 相同的居中偏移）。自动尺寸子元素两边都会拉伸填满交叉轴。
- **子元素列表不可变**：子元素在构造时通过 `StackPanelBuilder` 列表确定，不提供运行时增删子元素的 API；需要重建元素。属性与外观是响应式的。
- **`AreScrollSnapPointsRegular` / 滚动对齐点未实现**：WinUI 的 `GetRegularSnapPoints` / `GetIrregularSnapPoints` 与 `AreScrollSnapPointsRegular` 面向 `ScrollViewer` 滚动对齐，本库没有对应的滚动对齐点接口；StackPanel 也不提供内置滚动条（如需滚动，调用方包在滚动容器中）。
- **非法值归一**：`spacing` 的 `NaN` / `±∞` 归 `0`，有限负值保留；`padding` / `border_thickness` / `corner_radius` 的负值与非有限值归 `0`，不抛异常。
- **默认面板对齐**：NSH flex 容器内容默认可能拉伸或收缩，本库显式设置 `justify_start` / `items_stretch` 与子元素 `.flex_none()` 来贴近 WinUI 的“主轴依期望推进、交叉轴默认拉伸”行为；其余 flex 属性（如调用方给子元素设置的成长 / 收缩）仍可覆盖。
- **布局取整**：NSH 将布局结果取整到整点（DIP）；WinUI 在默认 `UseLayoutRounding` 下按设备像素取整，高 DPI 下位置可能有 1 像素以内的差异。
- **原生层未核验项**：本轮只在 150% DPI 的私有隐藏桌面上验证了浅色、深色与高对比度预览三种外观、Orientation 切换、Spacing 0..16 极值及跨轴居中；未在真实系统高对比度 / 减少动效开关、真实屏幕阅读器、触摸、RTL 系统、窄窗口、多显示器或 macOS 上复验 StackPanel 的嵌套、负间距、描边 / 圆角绘制与子元素裁剪。

## 验证

无窗口单测位于 [`src/controls/stack_panel.rs`](../../src/controls/stack_panel.rs) 的 `tests` 模块，运行：

```sh
cargo test --locked -p fluent-nsh --lib controls::stack_panel::tests::
```

十三项测试覆盖：

1. `settings_defaults_and_spacing_sanitization_follow_winui`：全部默认值（`Vertical`、`Spacing = 0`、无描边 / 背景）；`flexDirection` 的 `"column"` / `"row"` 映射；`spacing` 保留有限负值、非有限值归 `0`；`padding` / `border_thickness` / `corner_radius` 负值与非有限值归 `0`；全部链式设置方法。
2. `gallery_vertical_stack_places_40_dip_blocks_with_spacing`：Gallery 四个 40 × 40 矩形在纵向 StackPanel 中按 8 DIP 间距排列（y = 0, 48, 96, 144）。
3. `gallery_orientation_switches_between_vertical_and_horizontal_without_animation`：按压按钮切换 Orientation 后由纵排变为横排（x = 0, 48, 96, 144），布局帧更新且全程无动画项。
4. `spacing_skips_hidden_children_and_may_be_negative`：`.hidden()` 子元素不占空间与间距（6 个 50 高可见子元素 + 10 间距得到高度 350）；负间距 `-10` 使 50 高子元素位于 y = 0, 40, 80 相互重叠。
5. `padding_border_background_and_corner_radius_apply_around_the_stack`：10 DIP 内边距 + 1 DIP 描边后的内部位置、四角圆角、描边宽度 / 颜色、浅色与深色自适应背景。
6. `null_border_brush_paints_nothing_but_still_reserves_layout_space`：无 `border_brush` 时描边透明但仍占 3 DIP 布局空间，期望尺寸为 46 × 26（含内容）。
7. `children_never_shrink_in_a_constrained_panel_and_overflow_is_clipped`：200 × 40 子元素放进 100 × 50 纵向面板保持原尺寸并被裁剪；40 × 10 子元素放进 50 × 20 横向面板同样保持原尺寸。
8. `horizontal_stack_measures_wrapping_text_with_unbounded_width`：横向面板中的换行文本以自然单行宽度（> 300）测量；纵向面板中同一文本折到 ≤ 100 宽且高度 > 40。
9. `empty_stack_panel_sizes_to_padding_and_border`：空 StackPanel 期望尺寸为 `padding + border`（四边 5 + 1 得 12 × 12；非对称内边距与描边同样累加）。
10. `rtl_horizontal_stack_mirrors_children`：RTL 下 30 / 70 宽子元素在 300 宽横向面板中镜像到 x = 270 / 200。
11. `cross_axis_stretches_auto_children_and_keeps_explicit_sizes_at_start`：自动尺寸子元素填满交叉轴；显式 40 × 40 子元素停在交叉轴起点；加 `.self_center()` 后在 200 宽面板中居中于 x = 60。
12. `nested_stack_panels_lay_out_in_their_slots`：嵌套 StackPanel 在各自槽内按方向与间距排布。
13. `reactive_spacing_padding_border_corner_and_background_update_without_animation`：依赖信号变化时 `spacing`、`padding`、描边、圆角与自适应背景同时更新，切换深色外观后背景与描边颜色跟随，全程无动画项。

独立样张 [`showcase/src/bin/stack_panel.rs`](../../showcase/src/bin/stack_panel.rs) 复刻 Gallery StackPanel 样例：四个 40 × 40 红 / 蓝 / 绿 / 黄矩形居中放在 200 × 200 样本区，Orientation 单选组（默认 Vertical）实时切换方向，Spacing 滑块范围 0..16、步长 1、吸附刻度、默认 8。通过 `cargo build --locked -p fluent-nsh-showcase --bin stack_panel` 只构建这一个样张。

原生探针 [`scripts/windows/smoke_stack_panel.py`](../../scripts/windows/smoke_stack_panel.py) 在私有隐藏桌面（`hidden_desktop`）上运行样张，以投递窗口消息点击单选 / 滑块、通过 UI Automation 读取状态、PrintWindow 截图取色，不占用鼠标、不聚焦或激活窗口；`light`、`dark`、`high-contrast-preview` 三个用例全部通过，验证：

- 默认 Vertical 选中、Horizontal 未选中；Spacing 滑块范围为 `0..16`、默认值 `8`；四块均为 40 × 40 DIP 且纵向间距等于当前 Spacing。
- 点击 Horizontal 后单选状态切换、四块改为一排且横向间距为 8 DIP，交叉轴相对纵排偏移 80 DIP（`(200 - 40) / 2`，居中）。
- 拖动 Spacing 滑块到接近最大值（16 DIP）与最小值（0 DIP），纵排与横排的实测间距都跟随滑块当前值（容差 2 DIP）。
- 每种主题的页面画布颜色与主题一致（浅色 `(243,243,243)`、深色 `(32,32,32)`、高对比度预览 `(0,0,0)`），截图保存在 `target/stack_panel-smoke/<case>/<theme>-gallery.png`。
- 切换 Orientation 与调整 Spacing 后只等待布局稳定到最终几何，没有过渡帧或延迟。

完整命令结果与未验证项见 [Windows 验证记录](../validation-windows.md#stack-panel)。

## 相关

- [Canvas](canvas.md)：绝对定位的 Panel，同为无模板、无动画的布局面板。
- [Grid](grid.md)：行列布局的 Panel，同样支持 `Padding` / `BorderBrush` / `BorderThickness` / `CornerRadius` / `Background` 与无动画。
- [Border](border.md)：装饰容器，同样提供 `Padding` / 描边 / 圆角 / 背景以及可选的背景颜色过渡。
- [TextBlock](text-block.md)：常作为 StackPanel 子元素；横向 StackPanel 以无界宽度测量，纵向按面板宽度折行。
- [WinUI 样式规范](../winui-style-guide.md)：控件几何与基准。
