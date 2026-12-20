# Slider

对应 WinUI 的 `Slider`（`Slider_themeresources.xaml` 与 `DefaultSliderStyle`）。外观按官方模板逐层复刻：32 DIP 的行高、4 DIP 的轨道、18 DIP 的滑块盒（画成 22 DIP 的圆盘加 1 DIP 描边）、12 DIP 的强调色内点，以及 `TickPlacement` 的全部五种刻度布局。本实现保留 WinUI 的 `Header`、`Minimum` / `Maximum` / `StepFrequency` / `SmallChange` / `TickFrequency` / `SnapsTo` / `Orientation` 结构，因此在[独立样张](../../showcase/src/bin/slider.rs)里按 WinUI Gallery 的 Slider 页复刻了「无标题滑块」「范围与步长」（四项数值可编辑）、「刻度与 Snaps to」「垂直」四个示例，每例带 Gallery 式的 `Output` 行。外观取值依据见[WinUI 样式规范](../winui-style-guide.md)，逐项像素证据见[Windows 验证记录](../validation-windows.md)。源码在 [`src/controls/slider.rs`](../../src/controls/slider.rs)，回归在 [`scripts/windows/smoke_slider_specimen.py`](../../scripts/windows/smoke_slider_specimen.py)。

## 入口与参数

### `fluent_slider`

```rust
fluent_slider(
    header: impl Into<Prop<Option<SharedString>>>,
    value: impl Into<Prop<f64>>,
    settings: SliderSettings,
    change: impl Fn(f64) + 'static,
) -> View
```

### `fluent_slider_with_commit`

```rust
fluent_slider_with_commit(
    header: impl Into<Prop<Option<SharedString>>>,
    value: impl Into<Prop<f64>>,
    settings: SliderSettings,
    change: impl Fn(f64) + 'static,
    commit: impl Fn(f64) + 'static,
) -> View
```

`change` 对应 WinUI 的 `ValueChanged`：拖动过程中每次吸附到新值都回调一次。`commit` 是本库额外提供的结束通知：一次有变更的操作结束时回调一次，载荷是最终值。两者都是提案，`value` 由调用方持有；若不接受提案，结束后回到调用方的值。显示与交互使用同一组有效边界：反序端点互换；端点或跨度非有限时回退到 `0..100`；越界值夹在边界内，`NaN` 显示为最小值。这些归一化不会回写调用方。

### `SliderSettings`

| 方法 | 类型 | 默认 | 说明 |
| --- | --- | --- | --- |
| `min` | `impl Into<Prop<f64>>` | `0.0` | `Minimum`。大于 `max` 时两者互换，滑块不会画出空轨道。 |
| `max` | `impl Into<Prop<f64>>` | `100.0` | `Maximum`。 |
| `range` | `(min, max)` | — | 一次设置两端。 |
| `step` | `impl Into<Prop<f64>>` | `1.0` | `StepFrequency`。`0` 表示不吸附、任意值都可取；`max` 本身总是可达，最后一格可以比 `step` 短，与 WinUI 一致。 |
| `small_change` | `impl Into<Prop<f64>>` | `1.0` | `SmallChange`：方向键每按一次移动的量。 |
| `tick_marks` | `(frequency, placement)` | `(0.0, None)` | `TickFrequency` 与 `TickPlacement`。频率为 `0` 时不画刻度。 |
| `snaps_to` | `impl Into<Prop<SliderSnapTo>>` | `StepValues` | `SnapsTo`。有效 `Ticks` 从较小端点开始，每隔 `TickFrequency` 一格；非正或非有限的频率回退到 `StepValues`。 |
| `vertical` | — | 水平 | `Orientation="Vertical"`：填充从底部向上增长，最小值在底部，只在创建时读取一次（与 NSH 的 `axis` 一致）。 |
| `disabled` | `impl Into<Prop<bool>>` | `false` | `IsEnabled=false` 的配色与交互。 |

滑块横向填满父容器宽度（与 WinUI 默认的 `HorizontalAlignment="Stretch"` 一致），垂直版本填满父容器高度、轨道在宽度内居中；需要固定宽度时用定宽容器包住它：

```rust
view().w(px(200.0)).child(fluent_slider(header, value, settings, change))
```

`header` 为 `None` 时整行标题隐藏，但保留 4 DIP 的间距（`SliderTopHeaderMargin`）。标题同时是辅助技术的名称；无标题滑块需要像 Gallery 的 `AutomationProperties.Name="Simple example"` 那样命名时，在返回的 `View` 上调用 `.optional_label(...)`。

返回 `View`，可以继续链式设置宽度、外边距或无障碍属性。

## 样式默认值

| 项 | 值 | 依据 |
| --- | --- | --- |
| 轨道 | 4 DIP 厚，圆角 2 | `SliderTrackThemeHeight` / `SliderTrackCornerRadius`。 |
| 行高 | 水平 32 DIP，垂直宽 32 DIP | `SliderHorizontalHeight` / `SliderVerticalWidth`。 |
| 轨道上下留白 | 各 14 DIP | `SliderPreContentMargin` / `SliderPostContentMargin`。 |
| 滑块盒 | 18 × 18 DIP | `SliderHorizontalThumbWidth` / `Height`。 |
| 滑块圆盘 | 22 DIP 圆，圆角 10，1 DIP 描边 | 模板 `Border Margin="-2"` + `BorderThickness="1"`，画笔取 `SliderOuterThumbBackground` / `SliderThumbBorderBrush`。 |
| 内点 | 12 DIP 圆，居中（内缩 3 DIP） | `SliderInnerThumbWidth` / `Height`。 |
| 内点缩放 | 静止 0.86，悬停 1.167，按下 0.71，禁用 1.167 | 模板 `CommonStates` 对 `SliderInnerThumb` 的 `ScaleX` / `ScaleY`；注释给出的 14→12、12→14、14→10 换算。 |
| 内点动画 | 83 ms（静止、禁用）／167 ms（悬停、按下），`cubic-bezier(0,0,0,1)` | `ControlFastAnimationDuration` / `ControlNormalAnimationDuration` + `ControlFastOutSlowInKeySpline`。 |
| 刻度 | 1 × 4 DIP，外侧离轨道 4 DIP | `SliderOutsideTickBarThemeHeight` = 4；沿轴对齐滑块中心的行程，取自 [`TickBar::ArrangeOverride`](https://github.com/microsoft/microsoft-ui-xaml/blob/main/dxaml/xcp/dxaml/lib/TickBar_Partial.cpp)。WinUI 用 1 个物理像素作为刻度厚度，本库用 1 DIP。 |
| 刻度位置 | 轨道起 6 DIP、终 22 DIP、内嵌 14 DIP | 模板 `TopTickBar`（底对齐、下边距 4）、`BottomTickBar`（顶对齐、上边距 4）、内侧列 14 DIP。 |
| 标题间距 | 下 4 DIP | `SliderTopHeaderMargin="0,0,0,4"`。 |
| 字重 | 常规 | `SliderHeaderThemeFontWeight="Normal"`（与 ToggleSwitch 的 SemiBold 不同）。 |
| 字号 | 14 DIP | 模板继承的正文样式。 |
| 焦点环 | 外描边 2 DIP，偏移 2 DIP，颜色 `ink`（高对比度用 `focus`） | 系统焦点视觉的本地等价实现。 |
| 数值气泡 | 15 DIP 文本，内边距 8/3/8/5，圆角 4，1 DIP 描边 | `SLIDER_TOOLTIP_DEFAULT_FONT_SIZE` = 15、`put_Padding(8, 3, 8, 5)`、内容 `CornerRadius` = 4、画笔取 `ToolTipBorderBrush`（即 `ControlElevationBorderBrush`）。 |
| 气泡位置 | 水平：滑块正上方 20 DIP（键盘 12 DIP）；垂直：滑块左侧同样 20 / 12 DIP，并与滑块垂直居中 | `SetDefaultThumbToolTip` 用 `PlacementMode_Top`，偏移取 `DEFAULT_MOUSE_OFFSET` = 20 / `DEFAULT_KEYBOARD_OFFSET` = 12（`ToolTip_Partial.h:10-11`、`ToolTip_Partial.cpp:1275` 的 `InflateRect`）；垂直时按惯用手取 `Right` / `Left`，本库固定取右侧手不用的左边。 |
| 气泡阴影 | 海拔 Z = 32：Y 偏移 9、模糊 12、扩散 −2，黑色 14%（深色 26%）；高对比度不加阴影 | `ApplyElevationEffect(contentPresenter)` 取 `s_elevationBaseDepth` = 32（`ElevationHelper.cpp:19`），Z 32 对应本库 `theme_shadow` 的 flyout 配方（`src/theme.rs:102-135`）。 |
| 气泡配色 | 背景 `ControlSolidFillColorDefault`，描边 `ControlElevationBorderBrush`，文字 `TextFillColorPrimary` | `ToolTipBackground` / `ToolTipBorderBrush` 别名；与滑块圆盘同一套颜色。 |
| 气泡动画 | 167 ms 淡入淡出 | `ControlNormalAnimationDuration`，代替模板里的 `FadeInThemeAnimation`。 |
| 刻度上限 | 512 个 | 防止极小频率把布局撑爆；超过时只画前 512 个。 |

应用启用减少动效时，内点和气泡直接进入目标状态。

## 状态矩阵

轨道与刻度用 `ControlStrongFillColorDefault`；强调色填充与内点共用一套强调令牌。下表同时给令牌与合成值：浅色按页面 `#F3F3F3`、深色按 `#202020`。

| 状态 | 静止 | 悬停 | 按下 | 禁用 |
| --- | --- | --- | --- | --- |
| 轨道 | `ControlStrongFillColorDefault`<br>浅 `#72000000` → 134<br>深 `#8BFFFFFF` → 154 | 同静止 | 同静止 | `ControlStrongFillColorDisabled`<br>浅 `#51000000` → 166<br>深 `#3FFFFFFF` → 87 |
| 强调填充 | `AccentFillColorDefault`<br>浅 `#0067C0`<br>深 `#4CC2FF` | `AccentFillColorSecondary`<br>90% 不透明度 | `AccentFillColorTertiary`<br>80% 不透明度 | `AccentFillColorDisabled`<br>浅 `#37000000`<br>深 `#28FFFFFF` |
| 滑块圆盘 | `ControlSolidFillColorDefault`<br>浅 `#FFFFFF`<br>深 `#454545` | 同静止 | 同静止 | 同静止 |
| 圆盘描边 | `ControlElevationBorderBrush`<br>浅 `#0F000000`<br>深 `#33000000` | 同静止 | 同静止 | 同静止 |
| 刻度 | 同轨道 | 同轨道 | 同轨道 | 同禁用轨道 |
| 内嵌刻度 | `ControlFillColorInputActive`<br>浅 `#FFFFFF`<br>深 `#B31E1E1E` | 同静止 | 同静止 | 同轨道禁用色 |

高对比度下轨道用 `ink`、强调填充用 `action`（系统高亮色）、圆盘用按钮表面、描边与内点分别用 `ink` 与高亮色，刻度随轨道。

## 交互

[WinUI SnapsTo](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.slider.snapsto) 区分步长与刻度，[TickFrequency](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.slider.tickfrequency) 定义刻度间隔。公开文档没有明确非零起点、平局和不足一格的尾段。以下是本库为使刻度与交互一致而选择的规则，并非声称这些边界与 WinUI 逐项相同：

- 默认 `StepValues` 保留零基点和独立键盘间隔。`Ticks` 以归一化后的最小值为基点，不受刻度是否显示影响。指针取最近落点，正中间取较小值。末段不足一格时最大值仍可达，但不额外绘制一个整格刻度。
- 例如 `3..26`、频率 `10` 的落点为 `3、13、23、26`，从 `26` 后退一步到 `23`。外部值不在格点时不自动回写；按键先到该方向的相邻格点，翻页从当前位置数格，不再对齐第二套翻页网格。辅助技术的增减复用方向键逻辑。依赖旧零基点或旧翻页结果的 `Ticks` 调用方收到的提案可能变化。

- 按下轨道：值直接跳到指针位置，换算与 `MoveThumbToPoint` 相同——指针距离轨道起点的长度减去半个滑块，除以「轨长减滑块长」，再按 `SnapsTo` 吸附。滑块由此**跳值**，而不是先把指针追到滑块上。
- 按下滑块：从当前值开始拖动，位移除以「轨长减滑块长」再乘以范围，同样按 `SnapsTo` 吸附。
- 松手：先读取释放位置，再对有变更的操作发一次 `commit`。拖动期间每次吸附到新值发一次 `change`，不会连续重复发相同值。手势被取消或拖动中禁用时，不再拖动或提交；此前已由调用方接受的值不回滚。
- 键盘：方向键使用 `SmallChange`，`PageUp` / `PageDown` 使用范围的十分之一，键盘按各自的间隔吸附到最近的步点，不使用指针的 `StepFrequency`。`SnapsTo=Ticks` 时方向键用刻度频率，翻页取最接近的整数倍（至少一个刻度）；`Home` / `End` 直达两端。键盘或辅助技术步进改值后立即提交。
- 拖动期间滑块上方显示数值气泡（垂直滑块在左侧 20 DIP 处），内容随指针与数值实时更新；键盘调整后同样显示，焦点离开时收起。气泡和无障碍文本最多显示 4 位小数；默认按步长格式化，有效 `Ticks` 同时考虑刻度频率与两个端点的精度。
- 指针离开滑块：内点回到静止大小；拖动中内点保持按下尺寸。
- 禁用：不响应指针、键盘和辅助技术动作，配色切到禁用令牌。

滑块在轨道两端时，滑块盒完整留在轨道内：`min` 时盒左边缘贴轨道起点、`max` 时盒右边缘贴轨道终点，行程等于轨长减 18 DIP，与 `UpdateTrackLayout` 的 `track - thumb` 缩放一致。

## 已知偏差

- 触摸拖动也按指针的 20 DIP 间距（WinUI 的 `DEFAULT_TOUCH_OFFSET` 是 44），因为 NSH 的触摸事件不区分鼠标与触摸。
- 数值气泡画在控件内部而不是独立弹窗（WinUI 的 `ToolTip` 是 popup）：靠近窗口边缘或父元素被裁剪时气泡可能被裁掉；气泡不进无障碍树，数值仍由 `Adjustable` 角色的 value 暴露。
- NSH 0.7.2 的 Windows UIA `RangeValue` 提供当前值与边界，但 `SetValue` 只发一次增减动作，不能直接设置任意目标值；`SmallChange` / `LargeChange` 由后端估算，不是此控件的实际键盘步长。
- 本库的 `Value` 映射始终为线性，不提供对数刻度。
- 垂直滑块在容器比 32 DIP 宽时把轨道居中；WinUI 的垂直模板固定「14 / Auto / 14」三列，轨道靠左。居中是为了在不定宽的容器里保持视觉平衡，属于本库的取舍。
- 不支持 `IsDirectionReversed`（RTL 镜像）；NSH 的布局方向仍会把整个滑块镜像，但不会反转数值方向。
- `SnapsTo=Ticks` 且 `TickFrequency` 非正或非有限时回退到 `StepFrequency`；WinUI 在这种情况下没有可吸附的刻度。
- 刻度超过 512 个时只画前 512 个，其余由拖动的吸附逻辑保证仍然可达。

## 验证

[`smoke_slider_specimen.py`](../../scripts/windows/smoke_slider_specimen.py) 在真实窗口里覆盖：

- 几何：九个滑块的 UIA 边界分别等于 200×32、200×（36 + 标题行高）、290×32、100×100、200×32、4 个 120×32 DIP（带标题的一例多出 4 DIP 间距与一行标题）。
- 状态：禁用滑块 `IsEnabled=false`，其余为 true；悬停时内点从 0.86 长到 1.167（像素扫描宽度）。
- 交互：轨道跳值、滑块拖动、缺少末次 Move 的释放坐标、一次手势只提交一次；实时修改范围与步长、反序范围的端点、键盘和指针使用不同吸附间隔、切换 `StepValues` / `Ticks`、垂直最小值在底部、禁用不响应。
- 生命周期：拖动中禁用后不再变更或提交；提交回调移除滑块后不访问已销毁的状态。
- 刻度：检查各摆放方式，并验证端点刻度与滑块中心行程对齐。
- 配色：浅色、深色、高对比度预览下的轨道、强调填充、禁用轨道、刻度和圆盘。
- 数值气泡：用帧差与像素计数验证水平跟随、垂直在 −30 与 30 的位置、松手后消失，以及键盘调整与失焦后的显示状态。

`--case ticks` 单独运行水平、垂直偏移刻度和拒绝提案样张，核对 UIA RangeValue、滑块与刻度像素、回调次数和捕获取消。默认将三种外观、气泡、偏移刻度和生命周期的截图或 UIA 快照写入 `target/probe/slider/`，也可用 `--out` 指定目录。

Rust 侧 `cargo test -p fluent-nsh --lib` 覆盖取值换算、吸附、刻度序数、步长小数位、`TickPlacement` 的可见性与高对比度配色。

## 用法

```rust
// 简单：0–100，步长 1，无标题。
let value = signal(40.0);
view().w(px(200.0)).child(fluent_slider(
    None,
    value,
    SliderSettings::new(),
    move |next| value.set(next),
));

// 范围与步长：500–1000，步长 10，方向键每次 10。
fluent_slider(
    Some(SharedString::from("Control header")),
    signal(800.0),
    SliderSettings::new().range(500.0, 1000.0).step(10.0).small_change(10.0),
    |next| println!("{next}"),
);

// 刻度：每 20 一格，外侧显示，吸附到刻度值。
let snaps_to = signal(SliderSnapTo::StepValues);
fluent_slider(
    Some(SharedString::from("Example with ticks")),
    value,
    SliderSettings::new().tick_marks(20.0, SliderTickPlacement::Outside).snaps_to(snaps_to),
    move |next| value.set(next),
);

// 垂直：-50–50，每 10 一格。
view().w(px(100.0)).h(px(100.0)).child(fluent_slider(
    None,
    signal(0.0),
    SliderSettings::new().range(-50.0, 50.0).tick_marks(10.0, SliderTickPlacement::Outside).vertical(),
    |next| println!("{next}"),
));

// 受控提交：拖动中只预览，松手才写回。
fluent_slider_with_commit(
    Some(SharedString::from("Volume")),
    volume,
    SliderSettings::new(),
    move |next| preview.set(Some(next)),
    move |next| { volume.set(next); preview.set(None); },
);
```
