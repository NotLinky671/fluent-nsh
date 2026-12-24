# RatingControl

对应 WinUI 的 `RatingControl`（`RatingControl.cpp` 与 `RatingControl_themeresources.xaml`）。外观按官方模板逐层复刻：每颗星是 32 DIP 的字形盒、星心间距由 `ActualRatingFontSize`（16 DIP）加 `ItemSpacing`（默认 8 DIP）决定、填充层被裁到值、指针下的星放大而邻星回落到 `0.5` 下限。填充与占位两个语义（`Value` / `PlaceholderValue`）、清除语义（`IsClearEnabled`）与只读、禁用两档守卫都保留。外观取值依据见[WinUI 样式规范](../winui-style-guide.md)，逐项像素证据见[Windows 验证记录](../validation-windows.md)。源码在 [`src/controls/rating_control.rs`](../../src/controls/rating_control.rs)，回归在 [`scripts/windows/smoke_rating_control.py`](../../scripts/windows/smoke_rating_control.py)。

## 入口与参数

### `fluent_rating_control`

```rust
fluent_rating_control(
    caption: impl Into<Prop<Option<SharedString>>>,
    value: impl Into<Prop<f64>>,
    settings: RatingControlSettings,
    change: impl Fn(f64) + 'static,
) -> nsh_core::View
```

| 参数 | 类型 | 说明 |
| --- | --- | --- |
| `caption` | `impl Into<Prop<Option<SharedString>>>` | 星带之后的文字，对应 `RatingControl.Caption`。`None` 时整段隐藏，也不占间距。非空时同时作为辅助技术的可访问名称。 |
| `value` | `impl Into<Prop<f64>>` | 控件显示的评级。负数（`-1` 是 WinUI 的哨兵）表示"未评级"，`0` 也会被当作未评级。可传 `f64` 或响应式值。 |
| `settings` | `RatingControlSettings` | 其余 WinUI 属性，见下表。 |
| `change` | `impl Fn(f64) + 'static` | 用户请求的下一个值。组件不改状态，只在指针、键盘或辅助技术要求时回调。 |

### `RatingControlSettings`

全部字段都是 `Prop<_>`，可以传常量或响应式值。

| 方法 | 对应属性 | 默认 | 说明 |
| --- | --- | --- | --- |
| `max_rating` | `MaxRating` | `5` | 星数，至少为 1。 |
| `initial_set_value` | `InitialSetValue` | `1` | 未评级时按键第一次落到的值。 |
| `placeholder_value` | `PlaceholderValue` | `-1` | 未评级时显示的提示值，例如平均分。负数不显示。 |
| `is_clear_enabled` | `IsClearEnabled` | `true` | 再次按下值所在的星是否清除。关闭时最低停在第一颗星。 |
| `is_read_only` | `IsReadOnly` | `false` | 星仍绘制，指针与键盘都不改值。UI Automation 的 `RangeValuePattern.IsReadOnly` 随之变为 `True`。 |
| `item_spacing` | `RatingControlItemSpacing` | `8.0` | 相邻星心之间超出 16 DIP 的间距；负值会收紧。 |
| `disabled` | `IsEnabled` | `false` | 禁用配色，不响应指针、键盘或辅助技术激活。 |

## 样式默认值

| 项 | 值 | 依据 |
| --- | --- | --- |
| 字形盒 | 32 × 32 DIP | 模板 `FontSize="32"`（`RatingControlFontSizeForRendering`）。 |
| 星形墨迹 | 16 DIP | `ActualRatingFontSize = RenderingRatingFontSize / 2`；模板再以 `Margin="-8,-8,0,0"` 把字形盒向内收。 |
| 星心间距 | `16 + ItemSpacing` = 24 DIP | `CalculateStarCenter`。 |
| 行宽 | `MaxRating * 16 + (MaxRating - 1) * ItemSpacing` | `CalculateActualRatingWidth`。五星默认 112 DIP。 |
| 行高 | 32 DIP | 模板 `Height="32"`。 |
| 星形盒左边距 | `-8` DIP（首尾各外挂 8 DIP） | 模板两个 item 模板的 `Margin="-8,-8,0,0"`。 |
| 静止缩放 | `0.5` | 缩放表达式 `max(…, 0.5)` 在没有指针时取到的值。 |
| 指针下缩放 | 鼠标 `0.8`、触摸 `1.0` | `c_mouseOverScale` / `c_touchOverScale`。 |
| 缩放表达式 | `max(-0.0005 * pointerScalar * (x - focal)² + pointerScalar, 0.5)` | `ApplyScaleExpressionAnimation`。 |
| 缩放轴心 | 星心，即 `(16, 16)` 相对星盒 | 模板 `CenterPoint(16, 16, 0)`。 |
| 缩放时长 | 167 ms，`cubic-bezier(0, 0, 0, 1)` | 表达式动画由合成器每帧求值；这里取 `ControlFastAnimationDuration` 与 `ControlFastOutSlowInKeySpline` 作为最接近的等价。 |
| 标题间距 | 12 DIP | `c_captionSpacing`。 |
| 标题字号 | 14 DIP | 模板借用的 `CaptionTextBlockStyle`。 |
| 焦点环 | 外描边 2 DIP，偏移 2 DIP，颜色 `ink`（高对比度用 `focus`） | 系统焦点视觉的本地等价实现。 |

应用启用减少动效时，星形缩放直接落在目标姿态。

## 状态矩阵

填充色来自 `RatingControl_themeresources.xaml` 的 `CommonStates`，它只改 `ForegroundContentPresenter.Foreground`；未选中的轮廓始终是 `UnselectedForeground`。

| 状态 | 填充（选中星） | 轮廓（未选中星） |
| --- | --- | --- |
| `Set` | `AccentFillColorDefault`<br>浅 `#0067C0`、深 `#4CC2FF` | `TextFillColorSecondary`<br>浅 `#9E000000`、深 `#C5FFFFFF` |
| `PointerOverSet` | 同上 | 同上 |
| `Placeholder` | `TextFillColorPrimary`<br>浅 `#E4000000`、深 `#FFFFFF` | `TextFillColorSecondary` |
| `PointerOverPlaceholder`（含 `PointerOverUnselected`） | `ControlAltFillColorTertiary`<br>浅 `#0F000000`、深 `#0BFFFFFF` | 同上 |
| `Disabled` | `TextFillColorDisabled`<br>浅 `#5C000000`、深 `#5DFFFFFF` | `TextFillColorSecondary` |

高对比度下，选中星用 `Highlight`、占位用 `ButtonText`、指针悬停用 `GrayText`、禁用用 `GrayText`，轮廓仍是 `TextFillColorSecondary`。

填充层被裁到值：第 `i` 颗星的裁剪宽度是 `16 * min(max(value - i, 0), 1)`，所以 `3.5` 得到三颗满星和一颗半星。未评级时填充层整层裁掉，只剩轮廓。

## 动画

指针进出星带时，每颗星的缩放同时补间：

- **触发**：指针移入、移出，或按下期间横向拖动。
- **起态 → 终态**：指针下的星从 `0.5` 到 `0.8`（触摸 `1.0`），两跳以外的邻星留在 `0.5`。表达式是抛物线，距离星心越远越小，但不会低于 `0.5`。
- **层与属性**：每颗星的 `Scale.X` / `Scale.Y` 共用同一个值，轴心是星心；填充层与轮廓层在同一个星盒里，一起缩放。
- **时长与曲线**：167 ms，`cubic-bezier(0, 0, 0, 1)`。WinUI 的表达式动画由合成器逐帧求值、没有固定时长，这里取 `ControlFastAnimationDuration` 与 `ControlFastOutSlowInKeySpline` 作为最接近的等价。
- **中断**：指针移出时立即反向补间；按下期间不重置焦点位置，因此拖动预览持续跟随；失焦与禁用直接落位；卸载时星盒随元素消失。
- **减少动效**：补间时长取 `0`，直接落在目标姿态。

填充比例（`Clip`）不做补间：WinUI 的 `UpdateRatingItemsAppearance` 也是瞬时改裁剪矩形。

## 指针与键盘

- 星带上按下即把 `ceil(percentage * MaxRating)` 作为请求值，`percentage` 是相对整条星带的比例（不减首星偏移）。这使星带最右一像素也落在最后一颗星。
- 指针悬停只做预览（`ceil` 到整星），不提交；移出后回到原值。
- 按下值所在的星（且值不是满值，或按下的是满值的星）会清除；`IsClearEnabled=false` 时改为停在第一颗星。
- 左右方向键一次一颗星；上下方向键与左右等价；`Home` 清空、`End` 填满。满值时再按右保持不动，不会绕回未评级。
- 有小数时第一次按键先取整：右键向上取整后再加一，左键直接截断。
- 指针处理器绑定在星带上而不是整行，所以点在标题上不会改值——与模板把处理器绑在 `RatingBackgroundStackPanel` 一致。
- `is_read_only(true)` 时指针、方向键、`Home` / `End` 与辅助技术的增减动作都不改值，外观也不变（上游 `OnKeyDown` 与每个指针处理器都先查 `!IsReadOnly()`，`OnIsReadOnlyChanged` 是空实现）。`disabled` 另由平台禁用态拦住输入、焦点与点击。
- 触摸抬起结束预览，按住拖动期间预览继续跟随；元素失焦时清掉悬停焦点并落位到停止值。

## 无障碍

- 角色是 `Slider`（`AccessibilityRole::Adjustable`），带 `RangeValuePattern`：`Minimum=0`、`Maximum=MaxRating`。本库的 `AccessibilityValue` 只有 `min` / `max` / `now` / `text`，`SmallChange` / `LargeChange` 由平台按 `Adjustable` 统一映射成 `(max-min)/20` 与 `/5`；上游两者都是 `1.0`，但一次一颗星的步进与上游一致。
- `Value` 把未评级报成 `0`，`IsReadOnly` 由是否存在增减动作推导——所以 `is_read_only(true)` 时辅助技术看到只读。
- 值文本是 `3.5 of 5`，未评级时 `Not rated of 5`；上游用本地化资源串（`BasicRatingString` / `CommunityRatingString`），这里尚未本地化。
- 名称取 `caption`；无标题时（样张的占位行）不设名称，辅助技术只能用角色与值识别。
- 星形本身对辅助技术隐藏（`accessibility_elements_hidden`），只有整行是一个可访问元素。

## 已知偏差

- 字形用 Fluent System Icons 的 `star` filled / regular 矢量，而不是 `RatingItemFontInfo` 的 `E735` / `E734` 字体字形；两者形状一致但笔画细节不同。
- 图标包里的 `star 32` 带内边距，这里把 `viewBox` 收到墨迹边界（`3.4512 2.7202 25.0976 25.6839`），使 32 DIP 盒里的墨迹正好是 16 DIP。
- `RatingItemImageInfo`（`ItemInfo` 传图片）没有实现，只有字体/矢量路径。
- `PointerOverPlaceholder` 与 `PointerOverUnselected` 在模板里是同一套配色；这里也只用一个状态表示。
- 触摸的 `pointerScalar` 只能从触摸事件取到，鼠标路径恒为 `0.8`；手柄的 `PreviewKeyDown` 提交 / 取消（A / B）没有实现。
- 缩放时长是等价近似：WinUI 的表达式动画没有时长，这里按 `ControlFastAnimationDuration` 取 167 ms。
- 系统强调色的动态读取待实现，沿用 `#0067C0` 与 `#4CC2FF`。
- 高对比度预览按 `Palette` 的静态映射取色，未读取系统 `Highlight` / `ButtonText` / `GrayText` 的实时值。
- 当前布局只支持从左至右，未实现 RTL 镜像。

## 验证

[独立 RatingControl 探针](../../scripts/windows/smoke_rating_control.py)覆盖：四行样张的 UI Automation 树（`Slider` 角色、范围值、只读与禁用状态）、星带几何（行高 32 DIP、星心节距 24 DIP、带宽 112 DIP）、`3.5` 的三满一半、指针预览与按下提交、再次按下值星清除、标题不响应点击、悬停时指针下的星最宽、方向键与 `Home` / `End`、只读与禁用守卫、深色与高对比度配色、减少动效下直接落位。四张截图（浅色、深色、高对比度、减少动效）落在 `target/windows-rating-control/`。环境和结果见[Windows 验证记录](../validation-windows.md)。

探针的所有输入都用 `PostMessageW` 投递，不移动真实指针。

因为不移动真实指针，“悬停时指针下的星最宽”只能在真实指针恰好位于样张窗口上时断言：平台把 `WM_MOUSEMOVE` 当成用户的指针，首次投递后立刻武装 `TrackMouseEvent(TME_LEAVE)`，指针不在窗口上时系统随即补一个 `WM_MOUSELEAVE`，预览被清掉。探针用 `WindowFromPoint` 判断这个前提，不成立时打印跳过说明。预览算术由单元测试覆盖：`ceil` 到整星、越过右端钳到 `MaxRating`、星带下限 `-8` 处的空填充，以及悬停未清而焦点落到 `-100` 时会算出负填充、把整行星裁空的那个顺序。

只读守卫另做过负向对照：去掉守卫后 `Home` / `End` 各发一次请求，读数从 `4.25 (0 requests)` 变成 `4.25 (2 requests)`；恢复后回到 `0 requests`。

## 用法

```rust
// 可改的评级：调用方持有值
let rating = signal(3.5_f64);
fluent_rating_control(
    Prop::bind(|| Some(SharedString::from("Rating"))),
    rating,
    RatingControlSettings::new(),
    move |next| rating.set(next),
);

// 只读的平均分：指针与键盘都不改值
let average = signal(4.25_f64);
fluent_rating_control(
    Prop::bind(|| Some(SharedString::from("Average"))),
    average,
    RatingControlSettings::new().is_read_only(true),
    |_| {},
);

// 未评级时显示提示值，标题也省略
fluent_rating_control(
    Prop::bind(|| None::<SharedString>),
    -1.0,
    RatingControlSettings::new().placeholder_value(2.5),
    |_| {},
);

// 禁用
fluent_rating_control(
    Prop::bind(|| Some(SharedString::from("Disabled"))),
    3.0,
    RatingControlSettings::new().disabled(true),
    |_| {},
);
```
