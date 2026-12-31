# Viewbox

内容缩放装饰器。WinUI 里这是 `Microsoft.UI.Xaml.Controls.Viewbox`，本库对应 `fluent_viewbox`：把单个子元素以无限可用空间测量为自然尺寸，再按 `Stretch` 与 `StretchDirection` 把子元素缩放并放入自身可用的布局槽。它继承 `FrameworkElement` 而不是 `Control`，没有 `ControlTemplate`、视觉状态、焦点或动画。

实现位于 [`src/controls/viewbox.rs`](../../src/controls/viewbox.rs)，独立样张是 [`showcase/src/bin/viewbox.rs`](../../showcase/src/bin/viewbox.rs)。

## 上游出处

| 项 | 依据 |
| --- | --- |
| 类语义、`Child`（单子元素，可空）、`Stretch`、`StretchDirection` 与默认值（`Stretch = Uniform`、`StretchDirection = Both`） | [Viewbox 类](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.viewbox?view=windows-app-sdk-2.0) · [Viewbox.Child](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.viewbox.child?view=windows-app-sdk-2.0) · [Stretch](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.media.stretch?view=windows-app-sdk-2.0) · [StretchDirection](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.stretchdirection?view=windows-app-sdk-2.0) |
| 继承 `FrameworkElement`（非 `Control`），内部容器 `Border` + 左上角 `ScaleTransform`；`AddChild` 只允许一个子元素 | [官方 `Viewbox.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/core/core/elements/Viewbox.cpp) |
| `MeasureOverride`：以 `(∞, ∞)` 测量容器、取子元素期望尺寸、`ComputeScaleFactor(availableSize, childDesiredSize)`、期望尺寸为缩放后的尺寸 | [`Viewbox.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/core/core/elements/Viewbox.cpp) |
| `ArrangeOverride`：以 `finalSize` 重算 `ComputeScaleFactor`、写入 `ScaleX` / `ScaleY`、把容器排列到 `(0, 0, desiredSize)`、返回缩放后的尺寸 | [`Viewbox.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/core/core/elements/Viewbox.cpp) |
| `ComputeScaleFactor` 精确算法：仅约束轴参与；`Stretch.None` 或两轴均无限时不缩放；零内容走 `IsCloseReal(content, 0)` 分支；单轴约束时另一轴复制该轴比例；双轴约束按 `Uniform` 取较小、`UniformToFill` 取较大、`Fill` 保留各自；最后按 `StretchDirection` 夹到 `>= 1`（`UpOnly`）或 `<= 1`（`DownOnly`） | [`Viewbox.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/core/core/elements/Viewbox.cpp) |
| 默认 `HorizontalAlignment` / `VerticalAlignment = Stretch` 的排列偏移与布局裁剪：缩放后尺寸小于槽时居中，超过槽时退化为左上角并裁剪到槽边界 | [`framework.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/core/core/elements/framework.cpp)（`ArrangeCore` / `ComputeAlignmentOffset` / `UpdateLayoutClip`） |
| 样例：`Width/Height` 滑块（20–300，默认 200）驱动 Viewbox 宽高；`Stretch` 与 `StretchDirection` 单选组；Gray 15 DIP 描边 Border 内 DarkGray StackPanel，含四色 40 × 10 矩形行、`Slices.png`（90 × 90）与居中文本 “This is text.” | [WinUI Gallery `ViewboxPage.xaml`](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/Viewbox/ViewboxPage.xaml) · [`ViewboxPage.xaml.cs`](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/Viewbox/ViewboxPage.xaml.cs) |

## 入口与参数

```rust
fluent_viewbox(
    settings: ViewboxSettings,
    child: impl Element + Styled,
) -> impl Element + Styled

fluent_viewbox_empty(settings: ViewboxSettings) -> impl Element + Styled
```

`child` 是唯一的子元素，需要实现 `Element + Styled`（本库控件和 NSH 视图链都满足）。返回元素是普通的 `impl Element + Styled`，可以继续设置 `.w(...)`、`.h(...)`、外边距或由父容器拉伸；Viewbox 本身不暴露 `Accessible` / `Interactive`，需要无障碍名称或交互时设置在子元素上。`fluent_viewbox_empty` 对应 `Child = null` 的默认 Viewbox。

### `Stretch`

| 值 | 含义 | 对应 WinUI |
| --- | --- | --- |
| `Stretch::None` | 不缩放，子元素保持自然尺寸 | `Stretch.None` |
| `Stretch::Fill` | 宽高分别缩放填满可用空间 | `Stretch.Fill` |
| `Stretch::Uniform`（默认） | 等比缩放使整个子元素可见 | `Stretch.Uniform` |
| `Stretch::UniformToFill` | 等比缩放使子元素填满可用空间，超出轴被裁剪 | `Stretch.UniformToFill` |

### `StretchDirection`

| 值 | 含义 | 对应 WinUI |
| --- | --- | --- |
| `StretchDirection::Both`（默认） | 可放大也可缩小 | `StretchDirection.Both` |
| `StretchDirection::UpOnly` | 只允许放大（比例夹到 `>= 1`） | `StretchDirection.UpOnly` |
| `StretchDirection::DownOnly` | 只允许缩小（比例夹到 `<= 1`） | `StretchDirection.DownOnly` |

### `ViewboxSettings`

| 字段 | 类型 | 链式方法 | 默认 | 响应式 |
| --- | --- | --- | --- | --- |
| `stretch` | `Prop<Stretch>` | `stretch(..)` | `Stretch::Uniform` | 是 |
| `stretch_direction` | `Prop<StretchDirection>` | `stretch_direction(..)` | `StretchDirection::Both` | 是 |

两个枚举都是 `Copy` 值类型，实现 `Default`、`PartialEq`、`Eq`、`Hash`；`ViewboxSettings` 实现 `Default`、`Clone`、`Copy`，`new()` 返回默认设置。`Stretch` 的取值是枚举变体 `Stretch::None`（不是 `Option::None`）。

```rust
use fluent_nsh::controls::{Stretch, StretchDirection, ViewboxSettings, fluent_viewbox};

let scaled = fluent_viewbox(
    ViewboxSettings::new()
        .stretch(Stretch::Uniform)
        .stretch_direction(StretchDirection::Both),
    view().w(px(400.0)).h(px(100.0)),
)
.w(px(200.0))
.h(px(200.0));
```

## 布局与渲染语义

- **无限测量**：子元素放在一个绝对定位、单格 `max-content` 的舞台（stage）中测量，因此获得无限可用宽高，保持自己的自然尺寸；换行文本不会被 Viewbox 的宽度压窄。舞台的缩放 transform 不改变舞台的布局帧。
- **比例计算**：`compute_scale_factor(available, content, stretch, direction)` 逐行复刻官方 `CViewbox::ComputeScaleFactor`。只有有限（被约束）的轴参与比例；`Stretch::None` 或两轴都无限时比例为 `1 × 1`；内容宽或高接近 `0`（`<= 1e-5`）时该轴比例为 `0`；只约束一个轴时另一轴复制该轴比例；两轴都约束时 `Uniform` 取两轴比例的较小值、`UniformToFill` 取较大值、`Fill` 保留各自比例；最后 `UpOnly` 把比例夹到 `>= 1`，`DownOnly` 夹到 `<= 1`。非有限比例回退到 `1`。
- **期望尺寸**：根视图里放一个参与文档流的内部 sizer。自动轴报告 `自然尺寸 × 比例`，因此自动尺寸的 Viewbox 按缩放后的尺寸向父级报告；被约束的轴报告自然尺寸，使父容器（显式 `.w()` / `.h()`、拉伸、`MaxWidth` / `MaxHeight` / `MinWidth` / `MinHeight`）给出的约束仍体现在根视图的布局槽里，约束放宽时槽随自然尺寸恢复，比例重新按新槽计算。若某轴首次被识别为受约束时，槽比上一轮 sizer 小（最大值把槽夹住了；`MaxWidth` 可以大于、等于或小于自然宽度，例如自然 100 × 50、固定高 200，高度要求 400 宽的拟合，而 `MaxWidth = 200` 或 `100` 把槽夹到 200 / 100），该轴报告由另一轴约束推导出的拟合目标（400）而不是自然尺寸：根槽保持在最大值（或放宽后到拟合目标 400），比例按可用槽计算，最大值从任意初值放宽时槽都随拟合目标增长，不会被缩回自然宽度而锁死比例。没有另一轴约束时该目标就是自然尺寸。若两个轴同时被最大值夹住，分别用对方已被夹小的槽推导会互相依赖并锁在旧比例；此时两个轴都报告自然尺寸，使两个最大值同时或分别放宽时槽都能长回自然尺寸（自然 400 × 100、`MaxWidth 200` + `MaxHeight 50` → 200 × 50 / 0.5；同时放宽到 400 / 100 后恢复 400 × 100 / 1.0）。只有首次识别为受约束时记录这一点，因此显式 / 固定槽后续调整尺寸时仍报告自然尺寸。缩放后的尺寸始终由舞台的 `ScaleTransform` 表达。
- **排列与居中**：默认对齐方式（`Stretch`）下，缩放后的尺寸小于槽时在槽中居中（`(槽 − 缩放后尺寸) / 2`），大于槽时退化为左上角偏移 `0` 并被裁剪。舞台以左上角为缩放原点（`transform-origin: top-left`），位置等于上述偏移，并吸附到整设备像素（`round_to_nearest_pixel`，与 NSH 的帧边缘取整一致）。NSH 在布局根坐标中按设备像素取整每一帧的边缘，子元素的自然尺寸会受其容器位置的亚像素部分影响：若把居中偏移的亚像素值原样交给舞台，子元素（例如 14 DIP、取整前 16.8 DIP 高的文本）的自然尺寸会在 16 与 17 DIP 之间来回变化，反过来改变居中偏移，在 `watch_measure` → `effect` → 重排之间形成反馈环并耗尽每轮提交的虚拟布局轮次（表现为调整 `Width`/`Height` 时持续闪烁）。吸附后舞台的亚像素位置在槽尺寸变化时保持稳定，自然尺寸、比例与偏移在每轮提交内直接收敛。
- **裁剪**：根视图设置 `overflow: hidden`，把超出槽的缩放内容裁剪到布局槽边界，对应 WinUI 的布局裁剪（例如 `UniformToFill` 在窄槽中溢出，或 `UpOnly` 在大自然尺寸小槽中不缩小）。裁剪为矩形。
- **约束轴识别**：NSH 的布局没有公开的 `MeasureOverride` / 可用尺寸回调。本库用 `watch_measure` 观察舞台的自然尺寸与根视图的实际布局槽，再与上一轮布局使用的 sizer 尺寸比较：某轴槽尺寸与 sizer 相差超过 1 DIP 即标记该轴被约束，未标记的轴按无限可用长度参与比例计算。标记是粘性的，避免取整或恰好填满槽时被误判回自动轴；被约束轴通常报告的 sizer 是自然尺寸而非缩放后尺寸，所以父级放宽约束（例如 `MaxWidth` 200 → 400）时槽会随自然 sizer 增长，`observed` 变化后比例按新槽重算并恢复自然比例，不会锁死在旧的缩放尺寸。若某轴首次被识别为受约束时观察到槽比上一轮 sizer 小，说明最大值把槽夹住了（自然 100 × 50 + 固定高 200：高度要求 400 宽，槽被 `MaxWidth = 200`、`100` 或 `50` 夹住，即使 `MaxWidth` 小于或等于自然宽度）：该轴保持报告由另一轴约束算出的拟合目标（把该轴当作无限时得到的尺寸），而不是缩回自然尺寸。这样槽保持在最大值，最大值放宽时槽能随拟合目标增长并触发重算，比例不会停留在 1.0；没有另一轴约束时拟合目标等于自然尺寸，保持原有放宽恢复行为。当宽度与高度两个轴都首次因最大值被夹住时，不再用对方已缩小的槽互相推导，而是两个轴都报告自然尺寸，避免双轴拟合目标互相锁定在旧最大值（同时放宽 `MaxWidth` 与 `MaxHeight` 时槽随自然 sizer 长回并恢复自然比例）。然后通过 `effect` 把新的 sizer 尺寸、缩放比例与偏移写回信号，下一轮布局收敛。
- **RTL**：缩放原点、居中偏移与裁剪都按物理左上角计算，不随 `LayoutDirection::Rtl` 镜像。
- **空子元素**：`fluent_viewbox_empty` 没有舞台子元素，自然尺寸为 `0 × 0`；双轴约束槽中按官方零内容分支得到比例 `0`（`UpOnly` 时夹到 `1`）；自动尺寸时因没有可约束的轴，比例保持 `1` 但缩放后尺寸仍为 `0 × 0`。不绘制任何内容，仍按槽尺寸参与布局。
- **NSH 结构**：Viewbox 根视图下有两个内部子节点——不可见的 sizer（`opacity: 0`、`pointer-events: none`、`accessibility_elements_hidden`，仍参与布局）与绝对定位的舞台（承载子元素、缩放与偏移）。子元素的挂载帧相对舞台；排障时子元素位置等于舞台位置加子元素自身位置。

## 无障碍

Viewbox 继承 `FrameworkElement` 而非 `Control`，本身不提供 UIA 角色、名称、焦点或键盘操作，本库也不把它做成 Tab 停靠点；子元素保留各自的无障碍语义、焦点顺序与交互。内部 sizer 不绘制、不命中且从无障碍树隐藏；内部舞台是无标签的布局视图。返回元素只实现 `Element + Styled`，需要名称时请设置在子元素上。原生 UIA 树未在真实窗口中核验，见[已知偏差](#已知偏差)与[验证](#验证)。

## 动效

**Viewbox 没有官方动效。** 它继承 `FrameworkElement` 而非 `Control`，没有 `ControlTemplate`、`VisualStateGroup`、`Storyboard`、`ThemeTransition`、`AnimatedIcon` 或 Composition 关键帧。上游 [`Viewbox.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/core/core/elements/Viewbox.cpp) 只有 `InitInstance`、单子元素管理、`MeasureOverride`、`ArrangeOverride` 与 `ComputeScaleFactor`，没有 `Storyboard` / `Transition` / `Animation` / `VisualState` / `Composition` 引用；官方 Gallery 样例 `ViewboxPage.xaml` / `ViewboxPage.xaml.cs` 也没有过渡，滑块通过 `{x:Bind}` 直接改 `Width` / `Height`，单选组在 `SelectionChanged` 中直接赋 `Stretch` / `StretchDirection`。

本库不添加淡入、缩放补间或隐式过渡。`Stretch`、`StretchDirection`、子元素自然尺寸、布局槽与显式宽高变化都在下一次提交直接落到新的比例、偏移与布局；减少动效开关不会改变行为，因为本来就没有动画分支。无窗口测试在首次挂载与响应式更新（含按钮按压触发的 `Stretch` / `StretchDirection` 切换与子元素尺寸变化）后检查 `MountBatch`，断言没有 `LayoutAnimation`、`Animation` 或 `AnimationBindings` 项。

按用户不启动窗口、不占用鼠标的要求，没有在原生窗口上逐帧采样 Viewbox 变化；验证方式与未验证项见[验证记录](../validation-windows.md#viewbox)。修复 `Width`/`Height` 调整闪烁时，无窗口回归测试以布局次数、挂载项数量、自然尺寸 / 文本高度稳定性与比例 / 偏移断言代替真实窗口帧序列，同样未在原生窗口上逐帧复核。

## 已知偏差

- **没有 `MeasureOverride` / `ArrangeOverride`**：NSH 只暴露 CSS/Taffy 布局，没有自定义测量与排列钩子。本库用 `max-content` 舞台无限测量子元素、`watch_measure` 观察自然尺寸与根槽、`effect` 写回 sizer / 比例 / 偏移来近似官方两阶段布局。首次布局与内容变化可能需要一到两轮提交收敛；静态终态与官方一致，但过渡轮次中的中间帧可能不同。
- **约束轴为启发式识别**：官方在 `MeasureOverride` / `ArrangeOverride` 直接拿到 `availableSize` 与 `finalSize`；本库只能比较布局槽与 sizer，超过 1 DIP 容差才判为约束，并保持粘性。父容器恰好把自动轴拉伸到与 sizer 相同尺寸时该轴会被当作自动轴（比例 `1`，与“拉伸到同尺寸”结果相同）；显式宽高、父级拉伸与动态 `MaxWidth` / `MaxHeight` / `MinWidth` 放宽与收紧的正常情况由测试覆盖，更复杂的嵌套约束（例如父级按内容收缩后与 sizer 完全相等）未逐例对照 WinUI。约束轴上的 sizer 通常报告自然尺寸而非缩放后尺寸；当某轴首次被识别为受约束且其槽被最大值夹到上一轮 sizer 以下时（`MaxWidth` 可小于、等于或大于自然宽度），该轴报告由另一轴约束推导出的拟合目标（自然尺寸 × 另一轴拟合比例；没有另一轴约束时即自然尺寸），以保持最大值可见并在放宽时恢复；自动轴仍报告缩放后尺寸。因此内部 sizer 的布局帧不一定等于缩放后尺寸。拟合目标来自当前可用槽的比例，`Stretch::Fill` 等宽度不随另一轴缩放的模式下，超过拟合目标的 `MaxWidth` 放宽仍可能受探测目标限制。
- **内部节点**：根视图下多出不可见 sizer 与绝对定位舞台两个无标签节点；子元素在 NSH 树中比官方 `Border` 容器多一层舞台。
- **裁剪为矩形**：始终把内容裁剪到根视图布局槽，对应 WinUI 的布局裁剪；与 WinUI 一样不随圆角变化。
- **布局取整与对齐偏移吸附**：NSH 将布局结果取整到设备像素，高 DPI 下位置可能有 1 像素以内的差异；约束轴判定因此使用 1 DIP 容差。居中偏移吸附到整设备像素后，与官方 `ComputeAlignmentOffset` 的连续偏移相比最多相差半个设备像素（1× DPI 下 0.5 DIP，高 DPI 下更小），用于换取自然尺寸与比例的稳定收敛。
- **命中测试不随缩放变换**：NSH 的指针命中与 `press_at` 按布局帧判断，不应用舞台的 `ScaleTransform`；缩放后的子元素点击区域仍对应其未缩放的布局帧，而不是视觉上的缩放后区域。WinUI 的命中测试会跟随 `ScaleTransform`。本库未提供命中代理或缩放后的命中覆盖层，含交互子元素的 Viewbox 需由调用方评估这一偏差；该差异未被自动化探针覆盖。
- **单子元素与不可变内容**：只提供构造时的单个子元素与 `fluent_viewbox_empty`；没有运行时替换 `Child` 的集合 API，需要换内容时重建 Viewbox。`Stretch`、`StretchDirection` 与子元素自身属性仍可响应式变化。
- **没有 `Image` / `Rectangle` 专用类型**：子元素可以是任意 `Element + Styled`；图片、形状与文本分别使用 NSH `image` 与本库 `fluent_text_block` 等。
- **原生层未核验**：按用户要求未启动原生窗口或探针，因此未在原生 UIA 树、DPI / 文本缩放、真实高对比度或减少动效、触摸命中、RTL 系统、窄窗口与 macOS 上复验 Viewbox 及内部 sizer / 舞台；这些项目仍是待验证项。

## 验证

无窗口单测位于 [`src/controls/viewbox.rs`](../../src/controls/viewbox.rs) 的 `tests` 模块，运行：

```sh
cargo test -p fluent-nsh --lib viewbox::tests:: --locked
```

二十项测试覆盖：

1. `settings_and_scale_factor_follow_winui`：`Stretch` / `StretchDirection` 默认值与链式设置；`compute_scale_factor` 在 `None` / `Fill` / `Uniform` / `UniformToFill`、单轴约束复制比例、双轴无限不缩放、`UpOnly` / `DownOnly` 夹取、零内容与 `UpOnly` 提升零比例下的结果；`alignment_offset` 的居中与溢出退化。
2. `uniform_scales_child_into_an_explicit_box_and_centers_it`：400 × 100 子元素在 200 × 200 显式盒中 `Uniform` 比例 0.5、缩放后 200 × 50 居中于 `y = 75`；舞台缩放原点为左上角；双轴被约束时 sizer 报告自然尺寸 400 × 100 并透明参与布局；根视图裁剪；无动画项。
3. `stretch_and_direction_are_reactive_without_animation`：200 × 100 子元素在 300 × 300 槽中依次切换 `Uniform`（1.5，居中）、`Fill`（1.5 / 3.0）、`UniformToFill`（3.0，溢出）、`None`（1.0，居中）、`DownOnly`（夹到 1.0）、`UpOnly` 与 `Both`，舞台缩放与 sizer（双轴约束时保持自然尺寸）同步；全程无动画项。
4. `one_constrained_axis_copies_its_scale_and_stretched_slots_are_fitted`：flex 列父级拉伸宽度、高度自动（100 × 50 → 300 × 150，比例 3，sizer 宽 100、高 150）；`UpOnly` 在 50 × 50 小盒中保持 100 × 50 并从左上角裁剪；显式 `.w(300)` 加自动高度同样得到 300 × 150；flex 行父级拉伸高度、宽度自动（100 × 100 → 200 × 200，比例 2）；Grid 单元格双轴拉伸 400 × 100 进 300 × 300 得 `Uniform` 0.75、300 × 75 居中于 `y = 112.5`，sizer 报告自然 400 × 100。
5. `auto_sized_viewboxes_use_their_natural_size_and_measure_text_unbounded`：自动尺寸 Viewbox 报告自然 100 × 50 且不缩放；`TextWrapping::Wrap` 长文本以超过 300 DIP 的自然单行宽度测量（高度小于 40），Viewbox 跟随文本自然尺寸；无动画项。
6. `child_natural_size_changes_are_reactive_while_the_slot_stays_fixed`：按钮触发子元素 400 × 100 → 100 × 100 后，200 × 200 固定槽中的比例由 0.5 变为 2.0、sizer 随自然尺寸变为 100 × 100；无动画项。
7. `empty_viewbox_is_safe_and_reports_zero_scaled_size`：`fluent_viewbox_empty` 在 100 × 100 槽中根视图 100 × 100、sizer 与比例均为 0，无动画项。
8. `alignment_offsets_stay_physical_in_rtl_layout`：`LayoutDirection::Rtl` 下 100 × 50 子元素在 200 × 200 槽中比例 2、居中偏移 `y = 50` 不镜像。
9. `resizing_the_slot_does_not_oscillate`：200 × 200 显式盒中 100 × 50 子元素按按钮缩到 20 × 20，比例 0.2、舞台居中 `y = 5`、sizer 保持自然 100 × 50；额外多轮提交保持同一终态，不来回弹跳。
10. `resizing_gallery_content_settles_without_relayout_feedback`：复刻 Gallery 子树（Gray 15 DIP 描边 Border、DarkGray 面板、四色 40 × 10 矩形、90 × 90 图像与居中 “This is text.” 文本），在 `pixel_ratio = 1.0` 与 `1.25` 下连续把 `Width`/`Height` 从 200 每次减 10 调到 20：每步只产生一个提交批次、布局次数不超过 32、挂载项不超过 12、无待提交；舞台自然尺寸与文本高度（1× 下 17 DIP、1.25× 下 16.8 DIP）全程不变；比例等于 `槽宽 / 自然宽度`、居中偏移与设备像素吸附误差在半个设备像素内、双轴约束时 sizer 报告自然尺寸；全程无动画项。该测试在去掉偏移吸附后会失败（首步即跑满 8 轮虚拟布局、72 次布局与 60 个挂载项），用于回归闪烁修复。
11. `relaxing_a_size_constraint_restores_the_natural_size`：400 × 100 子元素在默认 `Uniform` 下加 `MaxWidth = 200` 得到槽 200 × 50、比例 0.5；按钮把 `MaxWidth` 放宽到 400 后槽恢复 400 × 100、比例 1.0；再收紧回 200 后回到 200 × 50 / 0.5；无动画项。直接回归“放宽约束后无法恢复自然尺寸”的 P1 缺陷。
12. `relaxing_a_height_constraint_restores_the_natural_size`：同一子元素加 `MaxHeight = 50`，放宽到 200 后恢复 400 × 100 / 1.0，再收紧回 50 回到 200 × 50 / 0.5；无动画项。
13. `relaxing_a_minimum_size_restores_the_natural_size`：100 × 50 子元素加 `MinWidth = 200` 得到 200 × 100 / 2.0，放宽到 50 后恢复 100 × 50 / 1.0，再收紧回 200 回到 200 × 100 / 2.0；无动画项。
14. `an_explicit_axis_equal_to_the_natural_size_does_not_oscillate`：显式 `.w(100)` 恰好等于子元素自然宽度、`.h(200)` 约束高度时保持比例 1.0、居中 `y = 75` 且多轮提交稳定；按钮把高度改为 100 后保持比例 1.0、居中 `y = 25`；无动画项。
15. `relaxing_gallery_max_width_settles_without_relayout_feedback`：在 Gallery 子树上只加响应式 `MaxWidth`（150 ↔ 300，高度自动），在 `pixel_ratio = 1.0` 与 `1.25` 下连续切换 6 次：每步一个提交批次、布局次数不超过 40、挂载项不超过 16、无待提交；自然尺寸与文本高度全程不变；放宽时槽恢复到自然宽度且比例回到 1.0，收紧时槽回到 150；居中偏移在半个设备像素内、sizer 宽度报告自然宽度而高度报告缩放后高度；全程无动画项。
16. `fixed_height_with_max_width_scales_uniformly`：自然 100 × 50 的子元素，固定高度 `.h(200)`，在按内容收缩的 flex 列父级中分别设 `MaxWidth = 200` 与 `400`：根槽 200 × 200 / 400 × 200，比例 2.0 / 4.0，内容缩放后 200 × 100 / 400 × 200，舞台自然帧 100 × 50 居中于 `y = 50` / 0；收敛后无待提交且无动画项。直接回归“固定高度与 MaxWidth 组合时比例停留在 1.0、内容停在 100 × 50”的 P1 缺陷。
17. `fixed_width_with_max_height_scales_uniformly`：对称场景，自然 50 × 100、固定宽度 `.w(200)`、`MaxHeight = 200` / `400`：根槽 200 × 200 / 200 × 400，比例 2.0 / 4.0，内容缩放后 100 × 200 / 200 × 400，舞台自然帧居中于 `x = 50` / 0。
18. `relaxing_max_width_with_fixed_height_rescales`：自然 100 × 50、固定高度 200 与响应式 `MaxWidth`：初始 200 → 槽 200 × 200、比例 2.0、内容 200 × 100；放宽到 400 → 槽 400 × 200、比例 4.0、内容 400 × 200；收紧到 300 → 槽 300 × 200、比例 3.0、内容 300 × 150、舞台 `y = 25`；再收紧回 200 → 回到比例 2.0；无动画项。
19. `relaxing_max_width_at_or_below_natural_width_scales_to_fixed_height`：自然 100 × 50、固定高度 200，`MaxWidth` 初始分别为 100（等于自然宽度；槽 100 × 200、比例 1.0、舞台 `y = 75`）与 50（小于自然宽度；槽 50 × 200、比例 0.5、舞台 `y = 88`），按钮放宽到 400 后都恢复槽 400 × 200、比例 4.0、舞台 `(0, 0, 100, 50)`；无动画项。回归 `MaxWidth` 初始值 ≤ 自然宽度时放宽仍锁死在 1.0 的 P1 缺陷。
20. `relaxing_both_maxima_restores_the_natural_size`：自然 400 × 100，同时设 `MaxWidth = 200` 与 `MaxHeight = 50` 得槽 200 × 50、比例 0.5、舞台自然帧 400 × 100；按钮同时放宽到 400 / 100 后恢复槽 400 × 100、比例 1.0；再同时收紧回 200 / 50 回到槽 200 × 50、比例 0.5；无动画项。回归双轴 `use_fit_target` 互相依赖导致比例锁死在 0.5 的 P1 缺陷。

约束轴与尺寸反馈相关的回归（第 11–20 项）覆盖 `MaxWidth` / `MaxHeight` / `MinWidth` 放宽与收紧、固定高度 + `MaxWidth` / 固定宽度 + `MaxHeight` 的混合约束放大与动态放宽（含 `MaxWidth` 从等于 / 小于自然宽度放宽）、双轴最大值同时放宽与收紧、恰好等于自然尺寸的显式轴，以及含文本的 Gallery 子树动态 `MaxWidth` 切换；它们与第 9、10 项共同确保修复约束恢复时不会重新引入调整尺寸的闪烁反馈环。

样张 [`showcase/src/bin/viewbox.rs`](../../showcase/src/bin/viewbox.rs) 复刻 Gallery Viewbox 样例（`Width/Height` 滑块、`Stretch` 与 `StretchDirection` 单选组、Gray 描边 Border 内的四色矩形行、图像与居中文本）并通过 `cargo build -p fluent-nsh-showcase --bin viewbox --locked` 编译；按用户要求未运行原生窗口。完整命令结果与未验证项见 [Windows 验证记录](../validation-windows.md#viewbox)。

## 相关

- [Canvas](canvas.md)：同为无模板、无动画的布局面板，使用 `max-content` 内部网格层无限测量子元素。
- [Grid](grid.md)：行列布局面板，使用 CSS grid 轨道与单元格裁剪。
- [Border](border.md)：Viewbox 样例子树的根，提供描边与背景。
- [TextBlock](text-block.md)：常作为 Viewbox 子元素；Viewbox 以无限宽度测量，换行文本保持自然单行宽度。
- [WinUI 样式规范](../winui-style-guide.md)：控件几何与基准。
