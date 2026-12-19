# ToggleButton

WinUI 的 `ToggleButton` 本质是「会保持选中状态的 Button」：未选中时套用 `DefaultButtonStyle`，选中时套用 `AccentButtonStyle`，尺寸、圆角、边框与填充动效都与 [`Button`](button.md) 同源。`fluent_toggle_button` 建立在 NSH 原生 `Toggle` 之上，指针、键盘和辅助技术都作用在同一个外壳上。

取值依据见 [WinUI 样式规范](../winui-style-guide.md)，逐项像素证据见 [Windows 验证记录](../validation-windows.md)。[外观与构造函数](../../src/controls/button/toggle.rs)复用按钮文字和内边距，与 ToggleSwitch 共用[松键提交逻辑](../../src/controls/toggle_input.rs)，回归在 [`scripts/windows/smoke_toggle_button_specimen.py`](../../scripts/windows/smoke_toggle_button_specimen.py)。

## 入口与参数

### `fluent_toggle_button`

```rust
fluent_toggle_button(
    label: impl Into<Prop<SharedString>>,
    checked: impl Into<Prop<bool>>,
    disabled: impl Into<Prop<bool>>,
    change: impl Fn(bool) + 'static,
) -> nsh_base::ToggleElement
```

| 参数 | 类型 | 说明 |
| --- | --- | --- |
| `label` | `impl Into<Prop<SharedString>>` | 可传字面量、`String` 或响应式 `SharedString`。显示文字和可访问名称共用同一个值。 |
| `checked` | `impl Into<Prop<bool>>` | 受控的选中状态。外壳据此切换未选中 / 选中外观，也是辅助技术读到的 `ToggleState`。 |
| `disabled` | `impl Into<Prop<bool>>` | 可传 `bool` 或响应式值。禁用时原生切换停止响应并应用禁用样式。 |
| `change` | `impl Fn(bool) + 'static` | 切换回调，携带点击后的目标值。调用方拥有状态，需在回调里写回 `checked`。 |

### `fluent_toggle_button_with`

```rust
fluent_toggle_button_with(
    accessibility_label: Prop<Option<SharedString>>,
    checked: impl Into<Prop<bool>>,
    disabled: impl Into<Prop<bool>>,
    change: impl Fn(bool) + 'static,
    content: impl IntoElement,
) -> nsh_base::ToggleElement
```

| 参数 | 类型 | 说明 |
| --- | --- | --- |
| `accessibility_label` | `Prop<Option<SharedString>>` | 显式可访问名称，支持常量和响应式值。传 `None` 时，Windows 可从可访问的子文本取名。 |
| `checked` / `disabled` / `change` | 同上 | 同文字入口。 |
| `content` | `impl IntoElement` | 调用方控制内容尺寸与内边距。外壳提供 32 DIP 最小高度和全部状态样式。 |

### `fluent_toggle_icon_button`

```rust
fluent_toggle_icon_button(
    accessibility_label: impl Into<Prop<SharedString>>,
    checked: impl Into<Prop<bool>>,
    disabled: impl Into<Prop<bool>>,
    change: impl Fn(bool) + 'static,
    icon: impl IntoElement,
) -> nsh_base::ToggleElement
```

为纯图标切换传入描述用途的非空名称，例如「加粗」。外壳暴露该名称，图标作为装饰内容处理。图标尺寸和点击区域由调用方指定。

## 行为

- 指针按下后在外壳内释放才切换；按下后移出再释放不切换，与 WinUI 的 Release 点击模式一致。
- `Space` 和 `Enter` 在松键时切换一次；长按产生的重复按键不切换，松键前失去焦点则取消。
- 辅助技术看到 `Button` 角色加「按下」状态；Windows 上额外暴露 `IToggleProvider`，`ToggleState` 为 On / Off，`Toggle()` 与鼠标点击走同一条切换路径。
- 自身禁用或继承 NSH `ToggleGroup` / `Toolbar` 的禁用状态时，交互和样式都进入禁用态，保留原有选中值。
- 组件是受控的：激活时只调用 `change(!checked)`，不改写传入的 `checked`。调用方写回后外壳才切换外观，因此状态可以放在应用自己的信号里，同时驱动其他内容。

## 样式默认值

尺寸可在返回的原生切换元素上用 `.size()`、`.max_w()` 等方法调整。内置状态填充绘制在独立子层上，给外壳追加 `.bg()` 只会改变子层下方的底色，不会替换内置填充。

| 项 | 值 | 依据 |
| --- | --- | --- |
| 最小高度 | 32 DIP | 模板 `MinHeight`。 |
| 内边距 | 左 11 / 上 5 / 右 11 / 下 6 DIP | 模板 `Padding`，仅文字入口。 |
| 圆角 | 4 DIP（`ControlCornerRadius`） | 模板 `CornerRadius`。 |
| 边框 | 1 DIP | 模板 `BorderThickness`。 |
| 字号字重 | 14 DIP / Regular | 模板内容呈现器继承的正文样式。 |
| 填充过渡 | 83 ms 线性 | [WinUI 的 `BackgroundTransition`](https://github.com/microsoft/microsoft-ui-xaml/blob/6218d50ca186b6bbdd84c483be0845f7f4f11bfc/controls/dev/CommonStyles/ToggleButton_themeresources.xaml#L180-L304)；减少动效时即时更新。 |
| 焦点环 | 外描边 2 DIP，偏移 2 DIP，颜色 `ink`（高对比度用 `focus`） | 系统焦点视觉的本地等价实现。 |

## 状态矩阵

未选中外观与 `Default` 按钮逐项相同，选中外观与 `Accent` 按钮逐项相同，所以同一套令牌直接按 `checked` 取值。填充是半透明层，合成值沿用 [Button 状态矩阵](button.md#状态矩阵)的读数和公式。

| 状态 | 未选中 | 选中 |
| --- | --- | --- |
| 静止 | `ControlFillColorDefault`<br>浅 `#B3FFFFFF` → 251<br>深 `#0FFFFFFF` → 45 | `AccentFillColorDefault`<br>浅 `#0067C0`<br>深 `#4CC2FF` |
| 悬停 | `ControlFillColorSecondary`<br>浅 `#80F9F9F9` → 246<br>深 `#15FFFFFF` → 50 | `AccentFillColorSecondary`<br>90% 不透明度 |
| 按下 | `ControlFillColorTertiary`<br>浅 `#4DF9F9F9` → 245<br>深 `#08FFFFFF` → 39 | `AccentFillColorTertiary`<br>80% 不透明度 |
| 禁用 | `ControlFillColorDisabled`<br>浅 `#4DF9F9F9` → 245<br>深 `#0BFFFFFF` → 42 | `AccentFillColorDisabled`<br>浅 `#37000000`<br>深 `#28FFFFFF` |

文字颜色：

| 状态 | 未选中 | 选中 |
| --- | --- | --- |
| 静止 | `TextFillColorPrimary`<br>浅 `#E4000000`<br>深 `#FFFFFF` | `TextOnAccentFillColorPrimary`<br>浅白、深黑 |
| 悬停 | 同静止 | 同静止 |
| 按下 | `TextFillColorSecondary`<br>浅 `#9E000000`<br>深 `#C5FFFFFF` | `TextOnAccentFillColorSecondary`<br>浅 `#B3FFFFFF`<br>深 `#80000000` |
| 禁用 | `#616161` / `#999999` | `TextOnAccentFillColorDisabled`<br>`#FFFFFF` / `#87FFFFFF` |

常规主题下，文字悬停时保持原色，按下时立即切到次级色。文字从外壳继承颜色；描边和焦点环也即时更新，不参与填充过渡。

## 边框

未选中用「上软下强」的抬升描边，选中用强调描边。浅色与深色的强边方向相反：浅色主题的上边是 `#DEDEDE`、下边是 `#B6B6B6`，深色主题的上边是 `#353535`、下边 `#303030`。两套方向被折叠进一个常量，而不是给深色单独覆盖，这样按下时还能把两侧一起收成软边。

| 状态 | 未选中 | 选中 | 高对比度 |
| --- | --- | --- | --- |
| 静止 | 随浅／深主题翻转的抬升描边 | 强调描边，强边在下 | 透明 |
| 悬停 | 同静止 | 同静止 | 未选中 Highlight；选中 ButtonText |
| 按下 | 四边收成 `#DEDEDE` 或 `#303030` | 透明 | HighlightText |
| 禁用 | `#DEDEDE` 或 `#303030` | 透明 | 透明 |

高对比度下，选中静止使用 Highlight 填充和 HighlightText 前景。选中悬停时，填充和描边都是 ButtonText，前景是 ButtonFace；选中按下时，填充和描边都是 HighlightText，前景是 Highlight。

### 选中填充画到外边框

WinUI 用一个内容呈现器绘制背景。选中且启用时，填充范围立刻扩到 `OuterBorderEdge`，垫在 1 DIP 描边下面；未选中或禁用时立刻回到 `InnerBorderEdge`。只有同一块填充的颜色以 83 ms 线性过渡，描边、文字和填充范围不会渐变。[模板](https://github.com/microsoft/microsoft-ui-xaml/blob/6218d50ca186b6bbdd84c483be0845f7f4f11bfc/controls/dev/CommonStyles/ToggleButton_themeresources.xaml#L180-L304) · [WinUI 合成动画实现](https://github.com/microsoft/microsoft-ui-xaml/blob/6218d50ca186b6bbdd84c483be0845f7f4f11bfc/dxaml/xcp/components/comptree/SharedTransitionAnimations.cpp#L100-L139)

本库保留同一个背景层，按状态即时改变它的内缩量，由独立描边层覆盖。按住鼠标再松开且指针仍在按钮上，填充从原状态的按下色过渡到新状态的悬停色；取消选中时，即使内部仍是强调色，描边下也不再显示这层填充。

## 已知偏差

- 没有第三态 indeterminate：NSH 的 `Toggle` 只带布尔状态，所以不支持 WinUI 的 `IsThreeState`。需要「混合」时用三个指示状态的外部控件表达。
- 填充由 NSH 插值和合成，WinUI 由 Windows Compositor 完成；未保证每个动画帧的像素值完全一致。
- 强调色使用 Windows 默认值 `#0067C0` 和 `#4CC2FF`，系统强调色的动态读取待实现。
- 抬升描边使用预合成颜色，在带色背景上的合成与原生渐变仍有差异；三像素渐变本身未绘制。

## 验证

[独立 ToggleButton 探针](../../scripts/windows/smoke_toggle_button_specimen.py)覆盖未选中与选中外观、`Space` / `Enter` 的按下／重复／释放各阶段、按下移出后不切换、直接和父组禁用、UI Automation 的 `IToggleProvider` 状态、双向切换的填充中间帧、取消选中时即时更新的边缘、减少动效，以及高对比度预览下选中静止、悬停和按下的颜色。运行方式与结果记录见 [Windows 验证记录](../validation-windows.md)。

## 用法

```rust
// 受控切换：回调提出目标值，状态留在应用侧
let bold = signal(false);
fluent_toggle_button("Bold", bold, false, move |on| bold.set(on));

// 与视图联动：工具栏按钮控制侧栏可见性
let sidebar = signal(true);
fluent_toggle_button(
    "Navigation pane",
    sidebar,
    offline.clone(),
    move |open| sidebar.set(open),
);

// 纯图标切换：名称描述用途，尺寸由调用方设置
fluent_toggle_icon_button(
    "Bold",
    bold.clone(),
    false,
    move |on| bold.set(on),
    svg(ImageSrc::svg_markup(BOLD_ICON)).size(px(24.0)),
)
.size(px(32.0));

// 自定义内容：尺寸与内边距由内容决定
fluent_toggle_button_with(
    Prop::bind(|| None::<SharedString>),
    checked.clone(),
    false,
    move |on| checked.set(on),
    view().px(px(12.0)).child(text("Pin to top")),
);
```
