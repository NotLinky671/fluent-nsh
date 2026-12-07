# ToggleSwitch

对应 WinUI 的 `ToggleSwitch`（`ToggleSwitch_themeresources.xaml` 与 `DefaultToggleSwitchStyle`）。外观按官方模板逐层复刻：40 × 20 DIP 的轨道、20 DIP 的滑块容器、12 DIP 的圆点、On/Off 内容叠放在同一列，以及 83 ms 的轨道交叉淡入。本实现还保留 WinUI 的 `Header`、`OnContent` / `OffContent` 结构，因此可以像 WinUI Gallery 一样展示"无头开关"和"带标题与自定义内容"两种形态。外观取值依据见[WinUI 样式规范](../winui-style-guide.md)，逐项像素证据见[Windows 验证记录](../validation-windows.md)。源码在 [`src/controls/toggle_switch.rs`](../../src/controls/toggle_switch.rs)，回归在 [`scripts/windows/smoke_toggle_switch_specimen.py`](../../scripts/windows/smoke_toggle_switch_specimen.py)。

## 入口与参数

### `fluent_toggle_switch`

```rust
fluent_toggle_switch(
    header: impl Into<Prop<Option<SharedString>>>,
    checked: impl Into<Prop<bool>>,
    disabled: impl Into<Prop<bool>>,
    change: impl Fn(bool) + 'static,
) -> nsh_base::ToggleElement
```

默认内容为 WinUI 的 `On` / `Off`，相当于模板里的 `OnContent="On"`、`OffContent="Off"`。

### `fluent_toggle_switch_with_content`

```rust
fluent_toggle_switch_with_content(
    header: impl Into<Prop<Option<SharedString>>>,
    on_content: impl Into<Prop<Option<SharedString>>>,
    off_content: impl Into<Prop<Option<SharedString>>>,
    checked: impl Into<Prop<bool>>,
    disabled: impl Into<Prop<bool>>,
    change: impl Fn(bool) + 'static,
) -> nsh_base::ToggleElement
```

| 参数 | 类型 | 说明 |
| --- | --- | --- |
| `header` | `impl Into<Prop<Option<SharedString>>>` | 轨道上方的标题，`None` 时整行隐藏，保留 4 DIP 的标题间距（对应 `ToggleSwitchTopHeaderMargin`）。标题也是辅助技术的可访问名称。 |
| `on_content` / `off_content` | `impl Into<Prop<Option<SharedString>>>` | 叠放在轨道右侧的两种内容，同时只有一种可见；`None` 时对应状态不显示文字。 |
| `checked` | `impl Into<Prop<bool>>` | 开关状态的唯一真相。可传 `bool` 或响应式值；组件自己不改状态，只在激活时回调请求的目标状态。 |
| `disabled` | `impl Into<Prop<bool>>` | 可传 `bool` 或响应式值。禁用时使用独立配色，不响应悬停、按压、键盘或辅助技术激活。 |
| `change` | `impl Fn(bool) + 'static` | 激活回调，载荷是请求的目标状态（当前值的反值）。 |

返回原生开关元素，宽度取内容宽（`min-width: 154`，对应 `ToggleSwitchThemeMinWidth`）并靠左对齐。标题与内容的文字对辅助技术隐藏，名称由根节点的可访问名称暴露；需要像 Gallery 的 `AutomationProperties.Name="simple ToggleSwitch"` 那样命名无标题开关时，在返回元素上调用 `.accessibility_label(...)`。

内容宽度由最宽的那一版决定：`Working` / `Do work` 共用同一列，切换时行宽不跳动。

## 样式默认值

| 项 | 值 | 依据 |
| --- | --- | --- |
| 轨道 | 40 × 20 DIP，圆角 10（胶囊） | 模板 `OuterBorder` / `SwitchKnobBounds`。 |
| 轨道最小宽度 | 154 DIP | 模板 `ToggleSwitchThemeMinWidth`。 |
| 外边框 | 1 DIP；普通主题仅关态，高对比度两态均绘制 | 模板 `ToggleSwitchOuterBorderStrokeThickness="1"`；`ToggleSwitchOnStrokeThickness` 在普通主题为 0、高对比度为 1。 |
| 滑块容器 | 20 × 20 DIP | 模板 `SwitchKnob`。 |
| 圆点 | 12 × 12 DIP，圆角 7 | 模板 `SwitchKnobOn` / `SwitchKnobOff`。 |
| 圆点内缩 | 4 DIP | 20 DIP 滑块容器内居中 12 DIP 圆点。 |
| 滑动行程 | 20 DIP | 轨道宽减滑块宽；关态 `TranslateX=0`，开态 `TranslateX=20`。 |
| 悬停圆点 | 14 × 14 DIP | 模板 `PointerOver` 状态。 |
| 按压圆点 | 17 × 14 DIP，胶囊形（圆角 7） | 模板 `Pressed` 状态把圆点扩到宽 17、高 14；圆角仍为 7，所以是圆角矩形而不是被拉伸的椭圆。开态靠右、关态靠左：按压时外缘留 3 DIP，另一端贴住滑块的内侧边缘。 |
| 标题间距 | 下 4 DIP | 模板 `ToggleSwitchTopHeaderMargin="0,0,0,4"`。 |
| 轨道上下留白 | 各 10 DIP | 模板 `ToggleSwitchPreContentMargin` / `PostContentMargin`，行高合计 40 DIP。 |
| 轨道与内容间距 | 12 DIP | 模板第二列 `Width="12"`。 |
| 字号 | 14 DIP | 模板继承的正文样式（`ControlContentThemeFontSize`）。 |
| 轨道淡入淡出 | 83 ms 线性 | 模板 `ControlFasterAnimationDuration` + 线性关键帧。 |
| 滑块滑动 | 167 ms，`cubic-bezier(0, 0, 0, 1)` | 模板用 `RepositionThemeAnimation`，其时长由系统预置且不可改；取 `ControlFastAnimationDuration` 与 `ControlFastOutSlowInKeySpline` 作为最接近的等价。 |
| 内容切换 | 即时 | 模板 `ContentStates` 的 `Duration="0"`。 |
| 圆点变色 | 即时 | 模板对 `Background` / `BorderBrush` 使用 `KeyTime="0"` 的对象动画。 |
| 焦点环 | 外描边 2 DIP，偏移 2 DIP，颜色 `ink`（高对比度用 `focus`） | 系统焦点视觉的本地等价实现。 |

应用启用减少动效时，淡入淡出、滑动与圆点变形都直接落在目标姿态。

## 状态矩阵

轨道填充是半透明层或强调色，最终颜色取决于背后底色。下表同时给令牌与合成值：浅色按页面 `#F3F3F3`、深色按 `#202020`。

| 状态 | 静止 | 悬停 | 按下 | 禁用 |
| --- | --- | --- | --- | --- |
| 关 | `ControlAltFillColorSecondary`<br>浅 `#06000000` → 237<br>深 `#19000000` → 29 | `ControlAltFillColorTertiary`<br>浅 `#0F000000` → 229<br>深 `#0BFFFFFF` → 42 | `ControlAltFillColorQuarternary`<br>浅 `#18000000` → 220<br>深 `#12FFFFFF` → 48 | `ControlAltFillColorDisabled`<br>透明（只留描边） |
| 开 | `AccentFillColorDefault`<br>浅 `#0067C0` → (0, 103, 192)<br>深 `#4CC2FF` → (76, 194, 255) | `AccentFillColorSecondary`<br>90% 不透明度 → (24, 117, 197)<br>深 → (72, 178, 233) | `AccentFillColorTertiary`<br>80% 不透明度 → (49, 131, 202)<br>深 → (67, 162, 210) | `AccentFillColorDisabled`<br>浅 `#37000000` → 191<br>深 `#28FFFFFF` → 67 |

关态描边用 `ControlStrongStrokeColorDefault`（浅 `#72000000` → 134，深 `#8BFFFFFF` → 154），悬停、按下同值；禁用切到 `ControlStrongStrokeColorDisabled`（浅 `#37000000` → 191，深 `#28FFFFFF` → 67）。普通主题下，开态不绘制描边。

圆点的颜色：

| 状态 | 静止 / 悬停 / 按下 | 禁用 |
| --- | --- | --- |
| 关 | `TextFillColorSecondary`<br>浅 `#9E000000` → 90<br>深 `#C5FFFFFF` → 204 | `TextFillColorDisabled`<br>浅 `#5C000000`、深 `#5DFFFFFF` |
| 开 | `TextOnAccentFillColorPrimary`<br>浅白、深黑 | `TextOnAccentFillColorDisabled` |

标题与内容在普通主题下用 `TextFillColorPrimary`，禁用切到 `TextFillColorDisabled`。悬停与按压只改轨道与圆点，文字不变。

高对比度下，关态填充为窗口底色、描边用 `ButtonText`，开态填充 `Highlight`、圆点 `HighlightText`。两态禁用时，轨道是窗口底色，描边、圆点与文字用 `GrayText`；开态此时仍有 1 DIP 描边。

## 动画

模板的开关过渡由两段组成：

- **轨道交叉淡入**：关态画在 `OuterBorder` 上、开态画在 `SwitchKnobBounds` 上，两层叠放，切换时各自在 83 ms 内线性淡入淡出，等效于一次颜色渐变。
- **滑块滑动**：`RepositionThemeAnimation` 把 20 × 20 的滑块容器从一端移到另一端；圆点本身不改变布局位置。
- **内容切换**：两个 `ContentPresenter` 叠放，`Visibility` 与 `Opacity` 在 `Duration="0"` 内交换，所以文字是瞬切而不是淡入。
- **圆点尺寸**：悬停从 12 补间到 14 DIP。按下时模板先应用靠边对齐与边距，再以 `cubic-bezier(0, 0, 0, 1)` 在 83 ms 内补间宽高；最终是 17 × 14 DIP 的胶囊。禁用态回到 12 DIP。

本实现用两个绝对定位的 40 × 20 图层做交叉淡入（`transition_opacity` + 线性 83 ms），用 `translate_x` 移动滑块容器（167 ms，`cubic-bezier(0, 0, 0, 1)`），内容两层只改不透明度、不动画。按住时，圆点先朝轨道中间挪 1 DIP，保持原来的形状，然后用 83 ms 的圆角裁剪补间展开成 17 × 14 DIP 胶囊，不做非等比缩放。胶囊收尾时距轨道外缘 3 DIP，另一端贴住滑块内侧边缘；开态与关态互为镜像。按压动效不提交状态，松开才切换。

## 拖动

在轨道或右侧状态文字按下并横向移动可拖动胶囊。触摸先识别手势方向：横向由开关接管，纵向仍可滚动父级内容。20 DIP 的指针行程映射到胶囊的 17 DIP 绘制行程，使胶囊抵达任一端时仍距轨道外缘 3 DIP，与起始开关状态无关。拖动期间颜色、On/Off 内容和无障碍状态保留原值；越过端点再折返时，须先走回超出的距离，滑块才会离开端点。

松手时，以 [WinUI `MoveCompleted` 的中点规则](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/dxaml/lib/ToggleSwitch_Partial.cpp#L442-L475)判定：朝另一端移动至少 10 DIP（含正好中点）才请求切换，否则回到原位，不触发回调。未触发拖动的点击仍按原规则切换。拖动预览不做补间；松手后以实际受控值为准回位，启用减少动效时直接落位。

## 已知偏差

- 滑块滑动时长是等价近似：`RepositionThemeAnimation` 的时长由系统预置、模板无法配置，这里取 167 ms；本实现也没有复制它的位移缓动曲线细节。
- WinUI 用布局宽高做补间；NSH 的样式过渡不支持布局宽高，因此在固定尺寸的盒子里补间圆角裁剪。按下先挪的 1 DIP 是本实现对初始位移的取值，不是 WinUI 模板里的位移动画令牌。
- 整个控件（含标题）是一个按钮，点击标题也会切换；与 WinUI 一样，标题不开始拖动。
- 捕获被取消、控件被禁用，或调用方在拖动途中改写状态时，放弃本次拖动，不提交新状态。与 WinUI 不同，当前布局只支持从左至右，未实现 RTL 的拖动方向镜像。
- 内容文字是单个 `Text`，不复制模板的 `OnContentTemplate` / `OffContentTemplate`；需要更复杂的内容时由调用方在上层排版。
- 焦点使用 Fluent NSH 共用焦点环，不逐像素复制 WinUI 系统焦点的横纵边距。
- 系统强调色的动态读取待实现，沿用 `#0067C0` 与 `#4CC2FF`。
- 高对比度预览按 `Palette` 的静态映射取色，未读取系统 `Highlight` / `ButtonText` / `GrayText` 的实时值。

## 验证

[独立 ToggleSwitch 探针](../../scripts/windows/smoke_toggle_switch_specimen.py)覆盖：两态开关的 UI Automation 树（Button 角色、Toggle 状态、隐藏的 On/Off 内容）、关态填充与圆点颜色、已开启后禁用的轨道与描边、真实指针下的悬停与按压、圆点内移后展开的分帧证据、拖动实时跟随、中点提交、不足回弹、两端限位与越界折返、失去捕获后取消、拖动后的 UI Automation Toggle、83 ms 轨道淡入与 167 ms 滑块滑动的分帧证据、Space 松开时提交、开启时右侧 32 DIP 指示环出现并持续旋转、关闭时消失、减少动效时直接落位，以及深色与高对比度的配色。加 `--touch` 可在 Windows 桌面注入触摸，检查开关横向提交与纵向滚动让行。四张截图（浅色、深色、高对比度、减少动效）落在 `target/probe/toggle-switch/`。环境和结果见[Windows 验证记录](../validation-windows.md)。

## 用法

```rust
// 简单开关：没有标题，用可访问名称补足语义
let automatic = signal(false);
fluent_toggle_switch(Prop::bind(|| None::<SharedString>), automatic, false, move |on| {
    automatic.set(on);
})
.accessibility_label(Prop::bind(|| Some(SharedString::from("Automatic updates"))));

// 带标题与自定义内容：状态由调用方持有
let working = signal(true);
fluent_toggle_switch_with_content(
    Prop::bind(|| Some(SharedString::from("Toggle work"))),
    Prop::bind(|| Some(SharedString::from("Working"))),
    Prop::bind(|| Some(SharedString::from("Do work"))),
    working,
    false,
    move |on| working.set(on),
);

// 禁用
fluent_toggle_switch(
    Prop::bind(|| Some(SharedString::from("Managed setting"))),
    true,
    true,
    |_| {},
);
```
