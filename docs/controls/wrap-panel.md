# WrapPanel

换行布局面板。WinUI 里这是 `Microsoft.UI.Xaml.Controls.WrapPanel`（Windows App SDK 2.0 Experimental，移植自 Windows Community Toolkit `WrapPanel`），本库对应 `fluent_wrap_panel`：沿 `Orientation`（默认 `Horizontal`）依次排列子元素，放不下时换到下一行或下一列，支持 `ItemSpacing`、`LineSpacing`、`Padding`、`ItemsStretch`（默认 `None`）与可选的 `Panel.Background`（默认 `null`）。它继承 `Panel` 而不是 `Control`，没有模板、视觉状态、焦点、键盘处理或动画；自身唯一的外观属性是 `Panel.Background`。

实现位于 [`src/controls/wrap_panel.rs`](../../src/controls/wrap_panel.rs)，独立样张是 [`showcase/src/bin/wrap_panel.rs`](../../showcase/src/bin/wrap_panel.rs)，原生探针是 [`scripts/windows/smoke_wrap_panel.py`](../../scripts/windows/smoke_wrap_panel.py)。

## 上游出处

| 项 | 依据 |
| --- | --- |
| 类语义、`Orientation`（默认 `Horizontal`）、`ItemSpacing`（默认 `0`）、`LineSpacing`（默认 `0`）、`Padding`（默认 `0`）、`ItemsStretch`（`WrapPanelItemsStretch.None` 默认 / `Last`）、折叠子元素不占空间与间距、仅在主轴可用空间受限时换行、RTL 镜像、不虚拟化；上游标注为 2.0 Experimental API | [Layout panels · WrapPanel](https://learn.microsoft.com/windows/apps/develop/ui/layout-panels#wrappanel) · [WrapPanel 类](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.wrappanel?view=windows-app-sdk-2.0) · [WrapPanel.ItemSpacing](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.wrappanel.itemspacing?view=windows-app-sdk-2.0) · [WrapPanel.LineSpacing](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.wrappanel.linespacing?view=windows-app-sdk-2.0) · [WrapPanel.Padding](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.wrappanel.padding?view=windows-app-sdk-2.0) · [WrapPanel.Orientation](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.wrappanel.orientation?view=windows-app-sdk-2.0) · [WrapPanel.ItemsStretch](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.wrappanel.itemsstretch?view=windows-app-sdk-2.0) · [WrapPanelItemsStretch](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.wrappanelitemsstretch?view=windows-app-sdk-2.0) |
| `Panel.Background`（默认 `null`） | [Panel.Background](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.panel.background?view=windows-app-sdk-2.0) |
| 测量 / 排列、行与列、间距、折叠跳过与末项拉伸公式 | [官方 `WrapPanel.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/WrapPanel/WrapPanel.cpp) · [`WrapPanel.h`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/WrapPanel/WrapPanel.h) · [`WrapPanel.idl`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/WrapPanel/WrapPanel.idl) |
| 样例：`Width="132"`、`ItemSpacing="4"`、`LineSpacing="4"` 的红 44 × 44、蓝 80 × 44、绿 44 × 44、橙 60 × 44 矩形（两行：红 + 蓝、绿 + 橙）；`ItemsStretch="Last"` 时橙不设显式宽度并填满剩余行宽 | [Layout panels · WrapPanel](https://learn.microsoft.com/windows/apps/develop/ui/layout-panels#wrappanel) |
| 官方 WinUI Gallery 样例（360 × 200 卡片、`ItemSpacing="8"`、`LineSpacing="8"`、`Padding="12"`、Alpha–Theta 边框，Orientation / 间距 / Padding / ItemsStretch 直接改属性） | [WinUI Gallery `WrapPanelPage.xaml`](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/WrapPanel/WrapPanelPage.xaml) · [`WrapPanelPage.xaml.cs`](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/WrapPanel/WrapPanelPage.xaml.cs) |

上游 `WrapPanel::MeasureOverride` 先减去 `Padding` 得到子元素可用尺寸，对每个子元素调用 `Measure`（包括折叠子元素），再用完整 `availableSize` 调用 `UpdateRows`。`UpdateRows` 从 `paddingStart` 起推进：按声明顺序遍历子元素，折叠子元素直接返回、不加间距；子元素期望尺寸与 `position` 之和再加 `paddingEnd` 超过可用主轴时把当前位置重置到 `paddingStart`、交叉轴前移上一行 / 列尺寸加 `LineSpacing` 并开始新行 / 列；最后声明的子元素在 `ItemsStretch::Last` 下把期望主轴尺寸设为 `parentMeasure.U - position.U`；随后把子元素矩形加入当前行 / 列，`position.U += desired.U + ItemSpacing`，并记录主轴最大值。期望主轴尺寸包含每行末尾的 `ItemSpacing` 再加 `paddingEnd`，期望交叉轴尺寸是最后一行 / 列位置加其尺寸再加 `paddingEnd`（不含末尾 `LineSpacing`）；没有可见子元素时只返回 `paddingStart + paddingEnd`。`ArrangeOverride` 在最终主轴尺寸小于期望尺寸时用最终尺寸重算；排列时按每行 / 列记录的期望主轴尺寸与行 / 列交叉尺寸生成槽，跳过折叠子元素；`FrameworkElement` 默认 `Stretch` 把显式尺寸子元素在槽内居中，自动尺寸子元素由槽拉伸；超出面板的内容由布局裁剪。

## 入口与参数

```rust
fluent_wrap_panel(
    settings: WrapPanelSettings,
    children: impl FnOnce(WrapPanelBuilder) -> WrapPanelBuilder,
) -> impl Styled + Accessible
```

`children` 按声明顺序通过 `WrapPanelBuilder` 添加子元素。返回元素实现 `Accessible`（其父 trait 为 `Element`）与 `Styled`，可以继续设置 `.w(...)`、`.h(...)`、`.label(...)`、透明度或 `background(...)`。子元素需要实现 `Element + Styled`（本库控件和 NSH 视图链都满足）。

### `WrapPanelOrientation`

| 值 | 含义 |
| --- | --- |
| `WrapPanelOrientation::Horizontal` | 默认；子元素从左到右填一行，满后换到下一行；RTL 下从右到左 |
| `WrapPanelOrientation::Vertical` | 子元素从上到下填一列，满后换到下一列；RTL 下列从右到左 |

### `WrapPanelItemsStretch`

| 值 | 含义 |
| --- | --- |
| `WrapPanelItemsStretch::None` | 默认；所有子元素沿主轴保持期望尺寸 |
| `WrapPanelItemsStretch::Last` | 最后声明的子元素沿主轴拉伸，填满其行 / 列剩余空间 |

### `WrapPanelSettings`

| 字段 | 类型 | 链式方法 | 默认 | 响应式 |
| --- | --- | --- | --- | --- |
| `orientation` | `Prop<WrapPanelOrientation>` | `orientation(..)`、`horizontal()`、`vertical()` | `Horizontal` | 是 |
| `item_spacing` | `Prop<f32>` | `item_spacing(..)` | `0` | 是 |
| `line_spacing` | `Prop<f32>` | `line_spacing(..)` | `0` | 是 |
| `padding` | `Prop<Edges<f32>>` | `padding(..)`、`padding_all(..)` | `Edges::all(0)` | 是 |
| `items_stretch` | `Prop<WrapPanelItemsStretch>` | `items_stretch(..)` | `None` | 是 |
| `background` | `Option<Prop<AdaptiveColor>>` | `background(..)` | `None`（`Background = null`，不绘制） | 是，随浅 / 深 / 高对比度自适应 |

- `item_spacing` / `line_spacing` 有限值直接使用（允许负值让子元素或行 / 列重叠）；`NaN` 与 `±∞` 归 `0`。
- `padding` 逐边取有限非负值；负值与非有限值归 `0`。
- `background` 是 `AdaptiveColor`，跟随浅色、深色与高对比度外观解析；默认不绘制（透明）。

### `WrapPanelBuilder`

| 方法 | 作用 |
| --- | --- |
| `new()` | 空的子元素列表 |
| `child(element)` | 按声明顺序追加一个子元素 |

- 子元素列表在构造时确定，不提供运行时增删子元素的集合 API；需要改变列表时重建面板。`orientation`、`item_spacing`、`line_spacing`、`padding`、`items_stretch` 与 `background` 都可以只改信号。

```rust
use fluent_nsh::controls::{
    WrapPanelItemsStretch, WrapPanelSettings, fluent_wrap_panel,
};

let panel = fluent_wrap_panel(
    WrapPanelSettings::new()
        .item_spacing(4.0_f32)
        .line_spacing(4.0_f32)
        .items_stretch(WrapPanelItemsStretch::Last),
    |wrap| {
        wrap.child(red)
            .child(blue)
            .child(green)
            .child(orange)
    },
)
.w(px(132.0));
```

## 布局与渲染语义

- **实现方式**：NSH 的布局基于 CSS/Taffy。根视图是开启 `flex_wrap` 的 flex 容器并加 `.flex_none()`（不随外层 flex 行收缩，与 WinUI 在无界主轴下保持单行一致）：`Orientation.Horizontal` 用 `row`，`gap_x = ItemSpacing`、`gap_y = LineSpacing`；`Orientation.Vertical` 用 `column`，`gap_x = LineSpacing`、`gap_y = ItemSpacing`。`Padding` 写入四边内边距，`Background` 响应式绘制在根视图上，根视图固定 `overflow_hidden`。子元素直接作为 flex 项，不加包装节点或容器，因此 `.hidden()`（`display: none`）的子元素完全不占空间也不占间距；面板不占用子元素的 `ElementRef`，而是在子元素自身节点上追加布局监听读取帧，调用方绑定的 `ElementRef` 与子元素已有的布局监听都保留，可继续用于焦点、浮层定位与尺寸测量。
- **换行条件**：主轴可用空间受限时，子元素按声明顺序依次放入当前行 / 列，放不下（加上 `ItemSpacing` 后超过内部宽度 / 高度）就换到下一行 / 列；每行 / 列的交叉尺寸是其中最大的子元素交叉尺寸。无界主轴（例如放在不限制宽度的横向父容器中）不换行，所有子元素排成一行 / 一列。主轴有界而由父级拉伸时（例如自动宽度面板放进固定宽度列容器），根视图被拉伸到槽宽并在槽内换行。
- **间距**：`ItemSpacing` 只加在同一行 / 列相邻可见子元素之间，`LineSpacing` 只加在相邻行 / 列之间；折叠子元素不产生间距。负 `ItemSpacing` / `LineSpacing` 会让相邻项或相邻行 / 列重叠。
- **末项拉伸**：`items_stretch = Last` 时最后声明的子元素是最后一个 flex 项并设 `flex-grow = 1`，填充该行 / 列剩余的内部主轴空间。最后子元素不设显式主轴尺寸时自动宽度 / 高度随之增长（官方样例 Orange 从 60 变成 84 DIP）；显式尺寸时本库会放大该子元素自身盒（见[已知偏差](#已知偏差)）。
- **子元素默认 `Stretch` 与居中**：自动交叉尺寸的子元素被 flex 拉伸填满行 / 列交叉尺寸；显式交叉尺寸较小时在行 / 列槽内居中（官方样例 Vertical 方向 44 宽 Red 居中于 80 宽第一列 `x = 18`）。居中由子元素自身节点上的布局监听收集帧，再由一个 `effect` 计算：按主轴起点把可见子元素分组成行 / 列；起点相同（例如每行只有一个子元素，或负 `ItemSpacing` 恰好抵消前一项主轴尺寸）时，再按前一项主轴尺寸加 `ItemSpacing` 是否应推进同排下一项、以及交叉轴行位置是否变化来区分是否换行，避免单子元素行被合并成同一行；取行 / 列内最大交叉尺寸为槽，再给仍停在交叉起点的子元素写回 `centered_offset(slot, ink)`（向下取整到设备像素，负值归 `0`）。子元素自己设置的 `.self_center()` / `.self_end()` 会被识别并保留；`.self_start()` 与默认 `Stretch` 在帧上无法区分，会像默认一样居中；调用方给子元素设置的相对 `left` / `top` 会被面板覆盖。
- **尺寸夹取与换行文本**：每个子元素设 `flex-shrink = 1`、`min-width = 0`、`min-height = 0`，等效于 WinUI 用行 / 列可用尺寸测量子元素并把期望尺寸夹到可用空间：比行 / 列更宽（高）的显式尺寸子元素被压缩到槽内，带 `TextWrapping::Wrap` 的 `TextBlock` 按行 / 列宽度折行并占满该行，后续子元素换到下一行。
- **RTL**：继承 NSH 的布局方向，水平行从右向左排列、垂直列从右向左放置；居中偏移在垂直 RTL 下按 CSS 右对齐改为负 `left`，水平 RTL 居中仍在 `top`。对称 `Padding` 与不依赖方向；左右不对称的 `Padding` 在 CSS 中保持物理左右（见[已知偏差](#已知偏差)）。
- **响应式**：`orientation`、`item_spacing`、`line_spacing`、`padding`、`items_stretch`、`background`、外观（浅 / 深 / 高对比度）以及面板自身宽高或子元素尺寸信号变化会在下一次提交直接落到新布局或新颜色，没有过渡帧。

## 无障碍

`WrapPanel` 是布局面板，本身不提供 UIA 角色、焦点、键盘操作或 Tab 停靠点；子元素保留各自的无障碍语义、焦点顺序与交互。返回元素实现 `Accessible`，调用方可用 `.label(...)` 给整个面板命名，子元素可各自设置标签（样张中四个矩形分别带 `Red rectangle` 等标签，Orientation / ItemsStretch 单选组在 UI Automation 中可定位）。根视图不拦截指针或焦点。

## 动效

**WrapPanel 没有官方动效。** 它是 `Panel` 而非 `Control`，没有 `ControlTemplate`、`VisualStateGroup`、`Storyboard`、`ThemeTransition`、`AnimatedIcon` 或 Composition 关键帧。上游 [`WrapPanel.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/WrapPanel/WrapPanel.cpp) 的 `OnPropertyChanged` 对 `ItemsStretch`、`Padding`、`ItemSpacing`、`LineSpacing`、`Orientation` 只调用 `InvalidateMeasure()` / `InvalidateArrange()`；[`WrapPanel.h`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/WrapPanel/WrapPanel.h) 与 [`WrapPanel.idl`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/WrapPanel/WrapPanel.idl) 中没有 `Storyboard` / `Transition` / `Animation` / `VisualState` / `Composition` 引用；官方 WinUI Gallery 样例 [`WrapPanelPage.xaml`](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/WrapPanel/WrapPanelPage.xaml) / [`WrapPanelPage.xaml.cs`](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/WrapPanel/WrapPanelPage.xaml.cs) 也没有过渡，Orientation、间距、Padding 与 ItemsStretch 控件直接改 `WrapPanel` 属性。

本库不添加隐式布局过渡、移动补间或动画。`orientation`、`item_spacing`、`line_spacing`、`padding`、`items_stretch`、`background`、面板宽度与子元素宽度的变化都在下一次提交直接落到新几何或新颜色；减少动效开关不会改变行为，因为本来就没有动画分支。无窗口测试在首次挂载、按钮按压切换 Orientation、ItemsStretch 与面板宽度、响应式间距 / 内边距 / 背景更新及浅色到深色外观切换后检查 `MountBatch`，断言没有 `LayoutAnimation`、`Animation` 或 `AnimationBindings` 项。

原生探针在私有隐藏桌面上运行，切换 Orientation 与 ItemsStretch 后只等待布局稳定到最终几何（不采样过渡帧），截图确认最终几何与颜色，见[验证](#验证)与 [Windows 验证记录](../validation-windows.md#wrappanel)。

## 已知偏差

- **自动尺寸包含的末尾 `ItemSpacing`**：上游期望主轴尺寸把每行最后一个子元素之后的 `ItemSpacing` 也算进去（`position.U` 在累加间距之后取最大值），本库使用 CSS flex `gap`，自动主轴尺寸只包含可见子元素与它们之间的间距（例如两个 120 宽子元素加 4 间距得 244，上游为 248）。显式宽高或父级拉伸槽下的换行、间距和子元素位置与上游一致；官方 132 DIP 样例有显式宽度，不受影响。
- **`ItemsStretch::Last` 的填充范围与显式尺寸子元素**：本库用 `flex-grow` 填满行 / 列的内容盒（已扣掉两侧 `Padding`），上游令 `desired.U = parentMeasure.U - position.U`，不扣 `paddingEnd` 且 `parentMeasure` 是含 `Padding` 的完整可用尺寸；`Padding` 非零时末项宽度会与上游相差 padding 部分。上游文档要求末项不要设显式主轴尺寸；若仍设置，上游只放大排列槽并由 `FrameworkElement` 把显式尺寸子元素居中在槽内，本库会把子元素自身盒拉伸到剩余空间。
- **居中偏移来自观察帧**：显式交叉尺寸的居中依赖子元素自身节点上报的布局帧。用 `.hidden()` 静态隐藏或在构造时重建子元素列表时隐藏子元素不会被观察、也不占空间与间距，结果与上游一致；若通过响应式 `state_inline_style` 把已显示子元素改成 `display: none`，CSS 仍会正确重排主轴，但被隐藏子元素的最后一帧可能留在居中计算里，影响同行的交叉槽或居中偏移，直到重建面板。极端负 `ItemSpacing`（小于前一个子元素主轴尺寸，使后一个子元素起点反而早于前一个）会让按起点分行的居中启发式误判，位置 / 换行仍由 CSS 正确给出。
- **子元素最小尺寸被清零**：为了复现 WinUI 把超长子元素夹到行 / 列宽度的行为，面板给每个子元素设 `min-width: 0`、`min-height: 0`，调用方在子元素上设置的最小宽 / 高不再阻止收缩；`flex-shrink` 也可能在交叉轴以外压缩内容。需要固定尺寸的子元素请用显式宽高。
- **相对偏移与自身对齐**：面板接管子元素的相对 `left` / `top` 用于居中，调用方设置的相对偏移会被覆盖；`.self_center()` / `.self_end()` 保留，`.self_start()` 与默认 `Stretch` 无法区分而同样居中；子元素大于行 / 列槽时居中偏移退化为 `0`（停在交叉起点）。
- **裁剪**：本库对根视图固定设置 `overflow: hidden`，负外边距、变换或故意越界的内容也会被裁到面板边界，裁剪为矩形，不随圆角变化；上游只在期望尺寸超过布局槽或子元素超出排列槽时施加布局裁剪。
- **`ArrangeOverride` 的窄槽重算**：上游只在最终主轴尺寸小于期望尺寸时重算行 / 列；本库直接让 CSS flex 以最终槽宽换行。常规父级槽与显式尺寸下结果一致；若最终槽宽介于期望尺寸与测量时可用宽度之间，上游会沿用测量时的行划分，本库按最终槽宽重新换行。
- **RTL 与非对称 `Padding`**：水平行、垂直列与子元素顺序在 RTL 下镜像；左右不对称的 `Padding` 在 CSS 中保持物理左右边，上游在 `FlowDirection.RightToLeft` 下镜像左右边距，对称 `Padding` 结果一致。
- **布局取整**：居中偏移用 `round_to_nearest_pixel` 吸附到整点可见像素，避免分数行原点把取整误差反馈给观察帧；NSH 将布局结果取整到整 DIP，高 DPI 下与 WinUI 设备像素取整可能有 1 像素以内的差异。
- **子元素列表不可变**：子元素在构造时通过 `WrapPanelBuilder` 确定，不提供运行时增删 API；需要重建元素。属性、外观与子元素自身尺寸 / 信号是响应式的。
- **上游 Experimental 状态**：`Microsoft.UI.Xaml.Controls.WrapPanel` 在 Windows App SDK 2.0 Experimental 2 引入、Experimental 4 把间距属性改名为 `ItemSpacing` / `LineSpacing`，上游仍标注为实验性 API，未来版本可能变化；本库按当前稳定类名与属性名提供。
- **原生层未核验项**：本轮只在 150% DPI 的私有隐藏桌面上验证了浅色、深色与高对比度预览三种外观的官方样例（Orientation 与 ItemsStretch 切换、四个矩形的几何、颜色与裁剪）；未在真实系统高对比度 / 减少动效开关、真实屏幕阅读器、触摸、RTL 系统、窄窗口、多显示器或 macOS 上复验响应式隐藏、极端负间距、非对称 padding 下的 RTL、末项显式尺寸、嵌套与空面板期望尺寸；未做与真实 WinUI 运行的并排对照。

## 验证

无窗口单测位于 [`src/controls/wrap_panel.rs`](../../src/controls/wrap_panel.rs) 的 `tests` 模块，运行：

```sh
cargo test --locked -p fluent-nsh --lib controls::wrap_panel::tests::
```

十九项测试覆盖：

1. `settings_defaults_and_spacing_sanitization_follow_winui`：默认值（`Horizontal`、间距 `0`、无内边距、`ItemsStretch::None`、无背景）；非有限间距归 `0`、有限负间距保留；内边距与非法值清理。
2. `official_horizontal_sample_wraps_into_two_rows`：官方 132 DIP 样例——红 `(0, 0, 44, 44)`、蓝 `(48, 0, 80, 44)`、绿 `(0, 48, 44, 44)`、橙 `(48, 48, 60, 44)`，面板 `132 × 92`，根视图 `overflow_hidden`，无动画项。
3. `items_stretch_last_fills_the_remaining_line_width`：`ItemsStretch::Last` 时未设宽度的橙拉伸为 `(48, 48, 84, 44)`（`132 - 44 - 4`），无动画项。
4. `hidden_children_are_skipped_without_spacing_and_lines_wrap`：`.hidden()` 子元素不占空间也不占间距，可见子元素 `a (0, 0)`、`b (50, 0)`、`c (0, 26)`、`d (50, 26)`，面板 `100 × 46`，无动画项。
5. `vertical_orientation_wraps_columns_with_swapped_spacings_and_centering`：`Vertical` 下 `ItemSpacing` 沿纵向、`LineSpacing` 沿横向；面板 `137 × 100`，第一列 `(0, 0)` 宽 60，第二列 `x = 67`；50 宽子元素居中于 `x = 5`，无动画项。
6. `explicit_cross_sizes_are_centered_and_auto_children_stretch_in_the_row`：60 高行中 20 高子元素居中 `y = 20`，自动尺寸子元素拉伸到 `60` 高，无动画项。
7. `wrapping_text_is_clamped_to_the_panel_inner_width`：换行 `TextBlock` 被夹在 100 DIP 面板内并折成多行，后续子元素落到下一行，无动画项。
8. `padding_and_background_apply_around_the_wrap_panel`：非对称内边距 `2 / 6 / 8 / 4` 使子元素从 `(4, 2)` 起排；`AdaptiveColor` 背景随浅色 / 深色外观切换，无动画项。
9. `empty_and_all_hidden_panels_size_to_padding`：空面板 `0 × 0`、内边距 5 为 `10 × 10`、全部隐藏仍为 `10 × 10`，无动画项。
10. `rtl_mirrors_horizontal_rows_and_vertical_columns`：RTL 水平行为红 `(88, 0)`、蓝 `(4, 0)`、绿 `(88, 48)`、橙 `(24, 48)`；垂直列从右向左、第二列 `x = 163`、50 宽子元素居中于 `x = 245`，无动画项。
11. `reactive_properties_reflow_immediately_without_animation`：按钮把方向从 Horizontal 切到 Vertical 并改间距 / 内边距 / 背景，子元素立即落到垂直列与居中位置，深色外观切换背景颜色，全程无动画项。
12. `narrowing_the_panel_rewraps_children_without_animation`：按钮把面板宽度从 132 收窄到 100，红 / 蓝 / 绿分成三行（面板 `100 × 140`），无动画项。
13. `negative_spacing_overlaps_children_and_lines`：`ItemSpacing = -6`、`LineSpacing = -4` 时 `a (0, 0)`、`b (34, 0)`、`c (0, 16)` 重叠，面板 `100 × 36`，无动画项。
14. `oversized_children_shrink_to_the_line_and_wrap_following_children`：200 宽子元素在 100 宽面板被夹到 100 宽，后续 30 宽子元素换行到 `y = 20`，面板 `100 × 40`，无动画项。
15. `child_specified_alignment_is_preserved_while_default_children_center`：`.self_end()` 子元素保持在行底 `y = 40` 不被居中，自动子元素拉伸到 `60` 高，无动画项。
16. `reactive_items_stretch_last_toggles_without_animation`：按钮在 `None` 与 `Last` 间切换 `items_stretch`，末项宽度在 `0` 与 `84` 间即时变化，往返均无动画项。
17. `wraps_only_when_the_available_main_space_is_limited`：不限制宽度的横向父容器中自动宽度面板保持单行（`244 × 20`，两个 120 宽子元素）；放在固定 132 宽列容器中被拉伸后按官方样例换成两行（`132 × 92`），无动画项。
18. `single_child_lines_do_not_share_centering_when_starts_match`：100 宽面板中 `80 × 20` 的 A 与 `80 × 100` 的 B 各占一行且主轴起点都为 `0`：A 保持 `(0, 0, 80, 20)`、B 为 `(0, 20, 80, 100)`；Vertical 对应 100 高面板中 `20 × 80` 的 A 与 `100 × 80` 的 B 各占一列，A 保持 `(0, 0, 20, 80)`、B 为 `(20, 0, 100, 80)`，无跨行 / 跨列重叠，无动画项。
19. `child_element_refs_and_layout_listeners_are_preserved`：子元素自带 `ElementRef` 和布局监听时挂载并完成居中 / 排列后，原 `ElementRef` 仍指向子元素自身节点，原布局监听仍被触发，子元素与邻居位置正确，无动画项。

独立样张 [`showcase/src/bin/wrap_panel.rs`](../../showcase/src/bin/wrap_panel.rs) 复刻官方 132 DIP 样例：`ItemSpacing` 与 `LineSpacing` 4，红 44 × 44、蓝 80 × 44、绿 44 × 44、橙高 44（`ItemsStretch::None` 时显式宽 60，`Last` 时无显式宽度），Orientation（Horizontal 默认 / Vertical）与 ItemsStretch（None 默认 / Last）两个单选组。通过 `cargo build --locked -p fluent-nsh-showcase --bin wrap_panel` 只构建这一个样张。

原生探针 [`scripts/windows/smoke_wrap_panel.py`](../../scripts/windows/smoke_wrap_panel.py) 在私有隐藏桌面（`hidden_desktop`）上运行样张，以投递窗口消息点击单选组、通过 UI Automation 读取选中状态、PrintWindow 截图取色，不占用鼠标、不聚焦或激活窗口；`light`、`dark`、`high-contrast-preview` 三个用例全部通过，验证：

- 默认 Horizontal 与 ItemsStretch None 选中；四个矩形的颜色区域相对红色左上角的 DIP 坐标与尺寸为红 `(0, 0, 44, 44)`、蓝 `(48, 0, 80, 44)`、绿 `(0, 48, 44, 44)`、橙 `(48, 48, 60, 44)`（容差 2.5 DIP）。
- 点击 ItemsStretch Last 后选中状态切换、橙变为 `(48, 48, 84, 44)`；切回 None 恢复原样。
- 点击 Orientation Vertical 后选中状态切换、列布局为相对红色左上角：红 `(0, 0, 44, 44)`、蓝 `(-18, 48, 80, 44)`、绿 `(74, 0, 40, 44)`（居中后右侧被 132 DIP 面板裁到可见 40 DIP）、橙 `(66, 48, 48, 44)`（右侧被裁到可见 48 DIP）；再切回 Horizontal 恢复原样。
- 每种主题的页面画布颜色与主题一致（浅色 `(243, 243, 243)`、深色 `(32, 32, 32)`、高对比度预览 `(0, 0, 0)`），截图保存在 `target/wrap_panel-smoke/<case>/<theme>-horizontal-none.png`、`<theme>-horizontal-last.png` 与 `<theme>-vertical-none.png`。
- 切换 Orientation 与 ItemsStretch 后只等待布局稳定到最终几何，没有过渡帧或延迟。
- 定向反例（[`scripts/windows/test_smoke_wrap_panel.py`](../../scripts/windows/test_smoke_wrap_panel.py)）证明布局断言能拒绝过期 None 布局、错误换行、未裁剪或未居中的 Vertical 布局以及方向互换。

完整命令结果与未验证项见 [Windows 验证记录](../validation-windows.md#wrappanel)。

## 相关

- [VariableSizedWrapGrid](variable-sized-wrap-grid.md)：固定瓦片 + 占用图的换行面板，同样继承 `Panel` 且无模板、无动画。
- [StackPanel](stack-panel.md)：单线堆叠的 Panel，同样继承 `Panel` 而非 `Control`。
- [Grid](grid.md)：行列布局的 Panel，同样支持固定尺寸单元格与无动画。
- [Border](border.md)：装饰容器，提供 `Padding` / 描边 / 圆角 / 背景。
- [WinUI 样式规范](../winui-style-guide.md)：控件几何与基准。
