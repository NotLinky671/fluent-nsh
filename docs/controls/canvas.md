# Canvas

绝对定位面板。WinUI 里这是 `Microsoft.UI.Xaml.Controls.Canvas`，本库对应 `fluent_canvas`：一个按 `Canvas.Left`、`Canvas.Top` 与 `Canvas.ZIndex` 排列子元素的面板。它继承 `Panel` 而不是 `Control`，没有模板、视觉状态、焦点或动画；只负责测量、排列和可选的 `Background`。

实现位于 [`src/controls/canvas.rs`](../../src/controls/canvas.rs)，独立样张是 [`showcase/src/bin/canvas.rs`](../../showcase/src/bin/canvas.rs)。

## 上游出处

| 项 | 依据 |
| --- | --- |
| 类语义、`Children`、`Background` 与附加属性默认值（`Left` / `Top` 默认 `0`，`ZIndex` 默认 `0`） | [Canvas 类](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.canvas?view=windows-app-sdk-2.0) |
| `Canvas.Left`、`Canvas.Top`、`Canvas.ZIndex`（`ZIndex` 有效范围 `-1,000,000` 到 `1,000,000`） | [Canvas.Left](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.canvas.left?view=windows-app-sdk-2.0) · [Canvas.Top](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.canvas.top?view=windows-app-sdk-2.0) · [Canvas.ZIndex](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.canvas.zindex?view=windows-app-sdk-2.0) |
| 自身视觉属性：`Panel.Background` 默认 `null` | [Panel.Background](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.panel.background?view=windows-app-sdk-2.0) |
| 无限测量、`0 × 0` 期望尺寸、按偏移与子元素期望尺寸排列、不裁剪 | [官方 `canvas.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/core/core/elements/canvas.cpp) |
| 样例：140 × 140 Gray Canvas、四色 40 × 40 矩形、Left / Top / ZIndex 三个滑块 | [WinUI Gallery `CanvasPage.xaml`](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/Canvas/CanvasPage.xaml) · [`CanvasPage.xaml.cs`](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/Canvas/CanvasPage.xaml.cs) |

`MeasureOverride` 先把期望尺寸置为 `(0, 0)`，再用无限可用尺寸 `(∞, ∞)` 测量每个子元素。`ArrangeOverride` 把每个子元素放在 `(Left, Top)`、大小取其自身期望尺寸，并原样返回 `finalSize`。排版层没有对 Canvas 施加裁剪，因此负坐标和越界子元素都可以画到自身边界之外。

## 入口与参数

```rust
fluent_canvas(
    settings: CanvasSettings,
    children: impl FnOnce(CanvasBuilder) -> CanvasBuilder,
) -> impl Element + Styled
```

`children` 按声明顺序通过 `CanvasBuilder` 添加子元素。返回元素是普通的 `impl Element + Styled`，可以继续设置 `.w(...)`、`.h(...)`、外边距、透明度或父容器布局。子元素需要实现 `Element + Styled`（本库控件和 NSH 视图链都满足）。

### `CanvasSettings`

| 字段 | 类型 | 链式方法 | 默认 | 响应式 |
| --- | --- | --- | --- | --- |
| `background` | `Option<Prop<AdaptiveColor>>` | `background(..)` | `None`（`Panel.Background` 为 `null`，不绘制） | 是，随浅 / 深 / 高对比度自适应 |

### `CanvasBuilder`

| 方法 | 作用 |
| --- | --- |
| `new()` | 空的子元素列表 |
| `child(element)` | 在 `(0, 0)` 添加子元素，`ZIndex` 为 `0` |
| `child_at(left, top, element)` | 在 `(left, top)` 添加子元素，`ZIndex` 为 `0` |
| `child_with_z(left, top, z_index, element)` | 在 `(left, top)` 添加子元素并指定 `ZIndex` |

- `left` / `top` 是 `impl Into<Prop<f32>>`，单位 DIP，可响应式变化，可为负值；非有限值（`NaN`、`±∞`）按 `0` 处理。本库使用 `f32`，官方附加属性是 `double`。
- `z_index` 是 `impl Into<Prop<i32>>`，可响应式变化；超出 `±1,000,000` 的值夹到边界。数值越大越先绘制、越早命中；相同值保持声明顺序；负值会落到默认 `0` 层的后面。
- Canvas 接管子元素的布局位置，请不要给同一个子元素再声明 `.left()` / `.top()` / `.right()` / `.bottom()` / `.z_index()` 或 `.absolute()`；子元素自身的尺寸、内外边距和样式仍由调用方决定。
- 子元素列表在构造时确定，不提供运行时 `Children` 增删集合；需要改变子元素集合时重建 Canvas。位置、`ZIndex` 与背景可以只改信号。

```rust
use fluent_nsh::controls::{CanvasSettings, fluent_canvas};

let panel = fluent_canvas(
    CanvasSettings::new().background(AdaptiveColor::rgb(0x808080, 0x808080)),
    |canvas| {
        canvas
            .child_with_z(20.0_f32, 20.0_f32, 1_i32, blue)
            .child_with_z(40.0_f32, 40.0_f32, 2_i32, green)
            .child_with_z(left_signal, top_signal, z_signal, red)
    },
)
.w(px(140.0))
.h(px(140.0));
```

## 布局与渲染语义

- **无限测量**：每个子元素拿到无限可用宽高，按自己的自然尺寸排版。长文本不会因为 Canvas 较窄而自动折行，除非子元素自己限宽或显式换行。
- **自身期望尺寸恒为 `0 × 0`**：Canvas 不根据子元素撑开。放进自动尺寸且不拉伸的父容器时会缩成 `0 × 0`；请显式给 `.w()` / `.h()`，或让父容器拉伸它（WinUI 行为相同）。
- **子元素保持自身尺寸**：排列使用子元素的期望尺寸，不拉伸到 Canvas 大小；不同大小的子元素互不撑开。子元素超出 Canvas 边界时不会被裁剪，负坐标也保留。
- **左上角物理坐标**：`Left` / `Top` 是从 Canvas 左上角起算的物理偏移，在 RTL 布局下不镜像。嵌套 Canvas 的子元素坐标相对于其直接所属的 Canvas。
- **背景**：`background` 为空时不绘制填充；设置了 `AdaptiveColor` 时按当前外观解析成颜色并作为 Canvas 根视图背景。背景不改变裁剪或子元素排列。
- **NSH 实现层次**：NSH 直接把绝对定位子元素交给布局时，会按父容器可用宽度约束测量，长文本因此变窄折行。本库在 Canvas 根视图内放一个绝对定位、铺满左上角的内部网格层，列 / 行轨道为 `max-content`，所有子元素放在同一格内、用相对 `left` / `top` 偏移和 `z-index` 定位，并让子元素对齐到格子起点。这样每个子元素获得无限测量、保持期望尺寸，Canvas 根视图仍报告 `0 × 0` 期望尺寸且不裁剪。NSH 会为内部层和 Canvas 生成覆盖越界子元素的 `Overflow` 区域，供原生命中测试使用。
- **命中与层叠**：`ZIndex` 同时决定绘制与命中顺序。子元素原有的可交互行为、焦点和样式保持不变；内部层不改写子元素自己的 app class。

## 无障碍

Canvas 是布局面板，本身不提供 UIA 角色、名称、焦点或键盘操作；本库不添加标签，也不把它做成 Tab 停靠点。子元素保留各自的无障碍语义、焦点顺序与交互。内部网格层是无标签的布局视图；原生 UIA 树未在真实窗口中核验，见[已知偏差](#已知偏差)与[验证](#验证)。

## 动效

**Canvas 没有官方动效。** 它是 `Panel` 而非 `Control`，没有 `ControlTemplate`、`VisualStateGroup`、`Storyboard`、`ThemeTransition`、`AnimatedIcon` 或 Composition 关键帧；[`canvas.cpp`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/core/core/elements/canvas.cpp) 只有布局与附加属性逻辑，官方 Gallery 样例也没有任何过渡。

本库不添加淡入、移动补间或隐式过渡。`Left` / `Top` / `ZIndex`、`Background` 或外观变化在下一次提交直接落到新位置、新顺序或新颜色；减少动效开关不会改变行为，因为本来就没有动画分支。无窗口测试在首次挂载与响应式更新后检查 `MountBatch`，断言没有 `LayoutAnimation`、`Animation` 或 `AnimationBindings` 项。

按用户不启动窗口、不占用鼠标的要求，本轮没有在原生窗口上逐帧采样 Canvas 变化；验证方式与未验证项见[验证记录](../validation-windows.md#canvas)。

## 已知偏差

- **坐标类型**：`left` / `top` 接收 `f32`（DIP），不是 WinUI 的 `double`；非有限值统一落到 `0`。
- **`ZIndex` 夹取**：超出 `±1,000,000` 的值夹到边界；`i32` 计算不会溢出。
- **内部网格层**：为复现无限测量，Canvas 根视图与子元素之间多一层无标签布局视图。视觉位置、尺寸、层叠、期望尺寸和裁剪语义与官方一致，但逻辑 / 无障碍树多一个中间节点。
- **不可变子元素列表**：只通过构造时的 `CanvasBuilder` 提供 `Children`，没有运行时增删子元素的集合 API。
- **子元素位置属性由 Canvas 接管**：不建议在传入的子元素上再组合 `.absolute()`、`.right()` / `.bottom()` 或手工 `.left()` / `.top()` / `.z_index()`。
- **没有 WinUI 形状类型**：不提供 `Rectangle` / `Ellipse` / `Line` / `Path` 的专用构件；任意 NSH 视图或本库控件都可以作为子元素。
- **原生层未核验**：按用户要求未启动原生窗口或探针，因此未在原生 UIA 树、DPI / 文本缩放、真实高对比度或减少动效、触摸命中与 macOS 上复验内部层和越界子元素；这些项目仍是待验证项。

## 验证

无窗口单测位于 [`src/controls/canvas.rs`](../../src/controls/canvas.rs) 的 `tests` 模块，运行：

```sh
cargo test -p fluent-nsh --lib canvas::tests:: --locked
```

六项测试覆盖：

1. `settings_and_clamping_follow_winui`：默认背景为空；`Left` / `Top` 接受有限值、负值，`NaN` / `±∞` 归零；`ZIndex` 夹到 `±1,000,000`。
2. `places_children_at_left_top_and_measures_them_unconstrained`：原点、正坐标、负坐标、嵌套 Canvas 与坐标清理；长换行文本在 140 DIP Canvas 中以超过 300 DIP 的自然单行宽度测量；子元素自身 app class（`opacity-50`）不被覆盖；无动画项。
3. `reports_zero_desired_size_and_never_clips_children`：自动尺寸 Canvas 为 `0 × 0` 且子元素仍按偏移放置；显式子元素越过 Canvas 右 / 下边界时保留尺寸、不裁剪，并生成覆盖越界内容的 `Overflow` 范围。
4. `z_index_orders_children_and_equal_values_keep_declaration_order`：负 `ZIndex`、相同 `ZIndex` 的声明顺序、不同尺寸子元素不被拉伸、默认背景透明且不裁剪、无动画项。
5. `reactive_offsets_z_index_and_background_update_without_animation`：偏移、`ZIndex` 与 `AdaptiveColor` 背景响应式更新，切换外观后背景跟随；按压按钮触发的所有更新批次均无动画项。
6. `left_and_top_stay_physical_in_rtl_layout`：父容器 `LayoutDirection::Rtl` 下 `Left` / `Top` 仍是物理左上角偏移。

样张 [`showcase/src/bin/canvas.rs`](../../showcase/src/bin/canvas.rs) 复刻 Gallery 样例并通过 `cargo build -p fluent-nsh-showcase --bin canvas --locked` 编译；按用户要求未运行原生窗口。完整命令结果与未验证项见 [Windows 验证记录](../validation-windows.md#canvas)。

## 相关

- [Popup](popup.md)：窗口内 overlay 浮层，负责定位目标、轻关闭与可选过渡。
- [TextBlock](text-block.md)：常作为 Canvas 子元素的只读文本。
- [WinUI 样式规范](../winui-style-guide.md)：控件几何与基准。
