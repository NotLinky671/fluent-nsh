# RatingControl

对应 WinUI 3 的 `RatingControl`（`RatingControl.cpp` 与 `RatingControl_themeresources.xaml`）。外观按官方模板逐层复刻：每颗星是 32 DIP 的字形盒、星心间距由 `ActualRatingFontSize`（16 DIP）加 `ItemSpacing`（默认 8 DIP）决定、填充层被裁到值、每颗星恒定画在 `0.5` 缩放下限（WinUI 3 不会移动缩放表达式的焦点，悬停只改填充与配色，见[动画](#动画)与[已知偏差](#已知偏差)）。填充与占位两个语义（`Value` / `PlaceholderValue`）、清除语义（`IsClearEnabled`）与只读、禁用两档守卫都保留。外观取值依据见[WinUI 样式规范](../winui-style-guide.md)，逐项像素证据见[Windows 验证记录](../validation-windows.md)。源码在 [`src/controls/rating_control.rs`](../../src/controls/rating_control.rs)，回归在 [`scripts/windows/smoke_rating_control.py`](../../scripts/windows/smoke_rating_control.py)。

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
| 星形缩放 | 恒定 `0.5` | 缩放表达式的 `max(…, 0.5)` 下限；WinUI 3 从不改写表达式读的 `starsScaleFocalPoint`，见[动画](#动画)。 |
| 缩放表达式 | `max(-0.0005 * pointerScalar * (x - focal)² + pointerScalar, 0.5)` | `ApplyScaleExpressionAnimation`；`pointerScalar` 初值 `c_mouseOverScale`，`focal` 恒为 `c_noPointerOverMagicNumber`。 |
| 缩放轴心 | 星心，即 `(16, 16)` 相对星盒 | 模板 `CenterPoint(16, 16, 0)`。 |
| 缩放时长 | 无 | 不补间：表达式在 WinUI 3 上恒定取值，控件用常量 `REST_SCALE` 直接绘制。 |
| 标题间距 | 12 DIP | `c_captionSpacing`。 |
| 标题字号 | 14 DIP | 模板借用的 `CaptionTextBlockStyle`。 |
| 焦点环 | 外描边 2 DIP，偏移 2 DIP，颜色 `ink`（高对比度用 `focus`） | 系统焦点视觉的本地等价实现。 |

减少动效设置对这个控件没有可去掉的动效：星形缩放恒定、填充裁剪本就是瞬时，见[动画](#动画)。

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

这个控件**没有缩放动效**，这是 WinUI 3 的实际行为，不是遗漏。

上游 `ApplyScaleExpressionAnimation`（`RatingControl.cpp:371`）给每颗星的 `Scale.X` / `Scale.Y` 起同一个表达式动画：

```
max(-0.0005 * pointerScalar * (starCenterX - starsScaleFocalPoint)² + pointerScalar, 0.5)
```

`starsScaleFocalPoint` 在构造时（`:114-115`）与 `PointerExitedImpl`（`:902`、`:1173`）都写成 `c_noPointerOverMagicNumber`（`-100`），而**指针移动的回调从不写它**：`OnPointerMovedOverBackgroundStackPanel`（`:842-857`）只算 `m_mousePercentage` 并调 `UpdateRatingItemsAppearance()`。焦点停在 `-100` 时，任何可达星心到焦点的距离都在 100 DIP 以上，抛物线项远小于 `0.5`，表达式恒等于下限——这正是每颗星只画 16 DIP（`ActualRatingFontSize = RenderingRatingFontSize / 2`）的原因。悬停因此只改两件事：填充到 `ceil(percentage * MaxRating)`，和 `CommonStates` 的填充画刷。

- **触发 → 终态**：指针移入/移出只切填充与配色；星盒尺寸、轴心都不变，所以没有可补间的量。
- **层与属性**：填充层与轮廓层同在一个 32 DIP 星盒内，两层一起保持在常量 `REST_SCALE = 0.5`。
- **时长与曲线**：无。上一版按 `ControlFastAnimationDuration` 取 `167 ms` 并补间，属于自行发明的动效，已删除。
- **中断**：因为无动效，没有中断、追赶或落位问题；快速划过时第一个可见帧就已经是终态。
- **减少动效**：`--reduced-motion` 下画面与常规一致（探针在两种渲染下断言同样的像素），因为本来就没有动效可去。

填充比例（`Clip`）同样不做补间：上游 `UpdateRatingItemsAppearance` 也是瞬时改裁剪矩形。

`docs/winui-style-guide.md#动效核对方法` 的五步在本控件上的结论：触发与终态相同（只换填充），没有中间过程，没有中断与减少动效差异——探针断言静止帧与四分之一秒后的帧逐像素一致，四种渲染各一张，见[验证](#验证)。

## 指针与键盘

- 星带上**释放**时把 `ceil(percentage * MaxRating)` 作为请求值（上游 `OnPointerReleasedBackgroundStackPanel`），`percentage` 是相对整条星带的比例（不减首星偏移）。这使星带最右一像素也落在最后一颗星。
- 按下后拖动，值在释放处决定：从第三颗星拖到第五颗星释放得到 5。拖动中的预览跟随指针（`PointerMoved` 期间就更新 `m_mousePercentage`）。
- 向左拖出星带再释放，`ceil` 得负数，`SetRatingTo` 钳到 0：可清除的行被清空，`IsClearEnabled=false` 的行停在一颗星。**提交只发生在 `on_touch` 的 `TouchPhase::End`**：NSH 对包括鼠标在内的每个指针都在释放位置报 `End`，并沿用按下时的触摸路径，指针拖出星带也会上报——等价于 XAML 的「按下捕获 + `PointerReleased`」。`onPressUp` 不能代替它：指针移动超过 10 DIP（`PRESS_SLOP`）时 NSH 会取消 Press 并当场发 `PressUp`，慢速拖动途中就会用中途位置评分；捕获丢失时它也会为取消的手势发 `PressUp`，而 XAML 的 `PointerCancelled` 只重置、不提交。
- 一次操作只提交一次：`onPress` 与 `onPressUp` 都不提交，`TouchPhase::End` 只在按住状态（`Start` 记录、可编辑）下提交一次。
- 指针悬停只做预览（`ceil` 到整星），不提交；移出后回到原值。
- 按下值所在的星（且值不是满值，或按下的是满值的星）会清除；`IsClearEnabled=false` 时改为停在第一颗星。
- 左右方向键一次一颗星；上下方向键与左右等价；`Home` 清空、`End` 填满。满值时再按右保持不动，不会绕回未评级。
- 有小数时第一次按键先取整：右键向上取整后再加一，左键直接截断。
- 指针处理器绑定在星带上而不是整行，所以点在标题上不会改值——与模板把处理器绑在 `RatingBackgroundStackPanel` 一致。
- `is_read_only(true)` 时指针、方向键、`Home` / `End` 与辅助技术的增减动作都不改值，外观也不变（上游 `OnKeyDown` 与每个指针处理器都先查 `!IsReadOnly()`，`OnIsReadOnlyChanged` 是空实现）。`disabled` 另由平台禁用态拦住输入、焦点与点击。
- 触摸与鼠标的按下、预览、释放、取消统一由 `on_touch` 驱动：`Start` 在可编辑时进入按住并记录位置，`Move` 更新预览，`End` 在释放点提交后按指针类型收尾（鼠标保留仍在其上的悬停预览，触摸结束预览），`Cancel`（含鼠标捕获丢失，NSH 以 `TouchPhase::Cancel` 上报）只清状态、不提交。`on_mouse_enter/move/leave` 只负责未按下的悬停预览：按住期间离开星带的 `MouseLeave` 不清预览（`Hover::leave` 在 `held` 时直接返回），与 XAML 捕获指针期间保持 `PointerOver` 一致。
- 元素失焦时清掉悬停焦点（`on_blur`）。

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
- **没有缩放动效，与 WinUI 2 不同**：WinUI 2 `dev` 分支的 `OnPointerMovedOverBackgroundStackPanel` 会写 `starsScaleFocalPoint`（并按 `c_touchOverScale` / `c_mouseOverScale` 切 `pointerScalar`），所以 WinUI 2 的星会在指针下放大。本库基准是 WinUI 3，按 WinUI 3 的行为恒定 `0.5`。若将来要跟随 WinUI 2，需要恢复焦点写入并补一个合成器动画，而不是加弹簧或猜测时长。
- 无法在本机运行官方 WinUI 3 Gallery 做真实对照（没有可运行的 WinUI 3 应用），所以上述判断来自官方 main 分支源码（`RatingControl.cpp` 全文与线上原文逐行核对过）。这一点在[Windows 验证记录](../validation-windows.md)里同样标注为「未取得官方运行截图」。
- 手柄的 `PreviewKeyDown` 提交 / 取消（A / B）没有实现。
- 系统强调色的动态读取待实现，沿用 `#0067C0` 与 `#4CC2FF`。
- 高对比度预览按 `Palette` 的静态映射取色，未读取系统 `Highlight` / `ButtonText` / `GrayText` 的实时值。
- 当前布局只支持从左至右，未实现 RTL 镜像。

## 验证

[独立 RatingControl 探针](../../scripts/windows/smoke_rating_control.py)覆盖：五行样张的 UI Automation 树（`Slider` 角色、范围值、只读与禁用状态）、星带几何（行高 32 DIP、星心节距 24 DIP、带宽 112 DIP）、`3.5` 的三满一半、释放提交、拖动改值、**跨过 10 DIP `PRESS_SLOP` 的多点慢速拖动只在释放点提交一次**、**按住途中失去捕获（`WM_CAPTURECHANGED`）不提交且事后可继续评分**、向左拖出清除、`IsClearEnabled=false` 时拖出停在一颗星、每次操作只提交一次、再次按下值星清除、标题不响应点击、悬停不提交也不改变行尺寸、方向键与 `Home` / `End`、只读与禁用守卫、深色与高对比度配色、减少动效下与常规渲染一致。每项检查都自己把值按到位（`rate`）而不是沿用上一项留下的值，所以任意一项都能单独重跑。运行前先 `cargo build -p fluent-nsh-showcase --bin rating_control`，探针只启动 `target/debug/rating_control.exe`，不会替你重建。

样张本身也是设置页：占位行的 `PlaceholderValue` 由一支 `0..5`、步长 `0.5` 的滑块驱动，`IsClearEnabled` 复选框推翻 / 恢复「拖出停在一颗星」的下限，页面顶部的 `Dark theme` 开关在浅色与深色之间切换。探针把这三点也当契约：`End` / `Home` 把滑块推到两端后占位行分别五格全填与全空，勾选复选框后同一次拖出从 `1.00` 变成 `not set`、取消勾选又回到 `1.00`，切换开关后页面底色从 `#F3F3F3` 变成 `#202020` 再变回来。四张整窗截图加每行的裁切（浅色、深色、高对比度、减少动效）落在 `target/windows-rating-control/`。环境和结果见[Windows 验证记录](../validation-windows.md)。

探针的所有输入都用 `PostMessageW` 投递，不移动真实指针，也不搬动窗口。这决定了悬停能证到什么程度：平台用**真实指针**判断悬停，投递 `WM_MOUSEMOVE` 后马上武装 `TrackMouseEvent(TME_LEAVE)`，真实指针不在窗口上时系统立刻补 `WM_MOUSELEAVE`，预览被清掉。曾试过把窗口（`SetWindowPos` + `SWP_NOACTIVATE`）挪到静止指针下方换取真实悬停，确认能得到填满一颗星的画面，但这条路已**删除**：那样会让样张在整段断言期间停在用户光标下，用户的下一次点击就落进样张里（实测过一次悬停读到 `3.00` 的事故），而且平台仍会按真实指针重新推导、不定期把悬停再擦掉，8 次连跑里出现「第三颗星没填」。所以探针只断言悬停**不该**做的事——不提交值（`Value` 与 `Changes` 都不变）、不改变行尺寸（UIA 尺寸）、离开后不残留（像素回到静止值）——并把「悬停把第 `i+1` 颗星填满」的算术交给单元测试：`ceil(percentage * MaxRating)`、释放点越界、星带下限 `-8` 处的空填充，以及焦点落在 `-100` 时算出负填充、把整行星裁空的那个顺序。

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
