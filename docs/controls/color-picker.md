# ColorPicker

对应 WinUI 的 `ColorPicker`（`ColorPicker.xaml`、`ColorSpectrum.xaml`、`ColorPickerSlider.cpp`、`ColorSpectrum.cpp`）。一个色相 / 饱和度取色面（方盒或圆环）、预览、明度滑块，按需出现的 Alpha 滑块与预览透明度，以及藏在 More 按钮后的 RGB / HSV / Hex 文本输入。外观、几何和输入规则按官方模板复刻：根面板宽 312–392 DIP、内边距 `0,4`，取色面 256–336 DIP 的方形，预览列 44 DIP 宽、左距 12 DIP，数值滑块与 Alpha 滑块是 32 DIP 行高、12 DIP 圆角轨道、18 DIP 滑块盒（画成 22 DIP 圆盘 + 10 DIP 内点）。

本库不实现 WinUI 的 `Orientation="Horizontal"` 与 `ColorSpectrumComponents`（除默认的 `HueSaturation` 外），保留其余公开开关：可见性、`IsAlphaEnabled`、`PreviousColor`、禁用、`ColorSpectrumShape`（Box / Ring）。与 WinUI 一致，取色面始终按满明度绘制，明度只改变第三个滑块轨道的渐变；色相单独保存，拖过灰色不会丢掉色相。

[独立样张](../../showcase/src/bin/color_picker.rs)按 WinUI Gallery 的 ColorPicker 页复刻：左侧 ColorPicker，右侧 7 个开关（`IsMoreButtonVisible`、`IsColorSliderVisible`、`IsColorChannelTextInputVisible`、`IsHexInputVisible`、`Alpha Enabled`，以及随 Alpha 启用的 `IsAlphaSliderVisible`、`IsAlphaTextInputVisible`）、`Colorspectrum shape` 的 Box / Ring 单选，以及 `ColorPicker applied on a Rectangle` 色块。外观依据见[WinUI 样式规范](../winui-style-guide.md)，逐项像素与 UIA 证据见[Windows 验证记录](../validation-windows.md)。源码在 [`src/controls/color_picker.rs`](../../src/controls/color_picker.rs)，回归在 [`scripts/windows/smoke_color_picker.py`](../../scripts/windows/smoke_color_picker.py)。

## 入口与参数

```rust
pub fn fluent_color_picker(
    color: impl Into<Prop<Rgba>>,
    settings: ColorPickerSettings,
    change: impl Fn(Rgba) + 'static,
) -> View
```

`color` 是控件显示的 `Rgba`（`r` / `g` / `b` / `a` 都是 0–1）。`change` 是提案：取色面、滑块、文本字段和辅助技术动作每次改色都会回调新颜色，由调用方写回 `color`；同一个信号可以同时驱动取色器和样张里的矩形。内部另存一份 HSV，因此经由灰色或外部把 `color` 换成别的颜色时，只有与显示值不同的提案才会被采纳。

返回 `View`，可继续链式设置宽度、外边距或无障碍属性。根面板宽 `w_full()` 并夹在 312–392 DIP 之间，与 WinUI 纵向模板的 `ColorPickerVerticalOrientationMinWidth` / `MaxWidth` 一致。

### `ColorPickerSettings`

全部字段是响应式 `Prop`，同名 builder 方法接受 `impl Into<Prop<T>>`。

| 方法 | 类型 | 默认 | 说明 |
| --- | --- | --- | --- |
| `is_color_spectrum_visible` | `Prop<bool>` | `true` | `IsColorSpectrumVisible`。隐藏后预览变为占满宽度的 44 DIP 色带。 |
| `is_color_preview_visible` | `Prop<bool>` | `true` | `IsColorPreviewVisible`。 |
| `is_color_slider_visible` | `Prop<bool>` | `true` | `IsColorSliderVisible`，即明度（第三维）滑块。 |
| `is_alpha_slider_visible` | `Prop<bool>` | `true` | `IsAlphaSliderVisible`；还要 `alpha_enabled` 为真才出现。 |
| `is_more_button_visible` | `Prop<bool>` | `false` | `IsMoreButtonVisible`：文本输入折进 More 按钮后。 |
| `is_color_channel_text_input_visible` | `Prop<bool>` | `true` | `IsColorChannelTextInputVisible`：RGB / HSV 切换框与通道字段。 |
| `is_alpha_text_input_visible` | `Prop<bool>` | `true` | `IsAlphaTextInputVisible`（Opacity 字段）；还要 `alpha_enabled` 为真才出现。 |
| `is_hex_input_visible` | `Prop<bool>` | `true` | `IsHexInputVisible`。 |
| `alpha_enabled` | `Prop<bool>` | `false` | `IsAlphaEnabled`：显示 Alpha 滑块与 Opacity 字段，Hex 变八位 `#AARRGGBB`。 |
| `previous_color` | `Prop<Option<Rgba>>` | `None` | `PreviousColor`：设置后预览下半部显示旧颜色。 |
| `disabled` | `Prop<bool>` | `false` | `IsEnabled=false` 的配色与交互。 |
| `spectrum_shape` | `Prop<ColorSpectrumShape>` | `ColorSpectrumShape::Box` | `ColorSpectrumShape`，另有 `Ring`。 |

`ColorSpectrumShape` 是 `Box` / `Ring` 两值枚举，默认 `Box`。`is_alpha_slider_visible` 与 `is_alpha_text_input_visible` 各自独立；`alpha_enabled` 是两者的总开关，关掉后已设置的 alpha 仍保存在颜色里，再打开会恢复。

## 样式默认值

| 项 | 值 | 依据 |
| --- | --- | --- |
| 根面板 | 纵向堆叠，内边距上下 4 DIP，宽 312–392 DIP | `ColorPicker.xaml` 根 Grid `Padding="0,4"`、`ColorPickerVerticalOrientationMinWidth` / `MaxWidth`。 |
| 取色面 | 256–336 DIP 正方形，圆角 4，描边 2 DIP | `ColorSpectrum` 的 Min / Max 约束、`ColorSpectrumCornerRadius`、`ColorPickerBorderStyle`。 |
| 取色面下方间距 | 16 DIP | `ColorSpectrumGrid Margin="0,0,0,16"`。 |
| 预览列 | 宽 44 DIP，左距 12 DIP，与取色面等高 | `ColorPreviewRectangleGrid Width="44" Margin="12,0,0,0"`，随行拉伸。 |
| 预览（无取色面时） | 占满宽度，高 44 DIP | `ColorSpectrumCollapsed` 视觉状态：`Width=NaN, Height=44, Margin=0, ColumnSpan=2`。 |
| 预览内容 | 棋盘底 + 当前色铺满；有 `previous_color` 时旧色占下半；2 DIP 边框 | 模板的 Checkered / ColorPreview / PreviousColor / BorderRectangle 四层。 |
| 明度滑块行 | 32 DIP 行高，轨道 12 DIP 高、圆角 6，居中（上 10 DIP）；行下间距 6 DIP | `ColorPickerSlider` 模板 + `ThirdDimensionSliderGrid Margin="0,0,0,6"`。 |
| Alpha 滑块行 | 同上，棋盘底 + 0→1 Alpha 渐变；行下间距 16 DIP | `AlphaSliderGrid Margin="0,0,0,16"`。 |
| 滑块滑块盒 | 18 DIP，圆盘画 22 DIP（外扩 2）、圆角 10、1 DIP 描边，内点 10 DIP 居中 | `SliderHorizontalThumbWidth/Height`、`SliderThumbCornerRadius`、`ColorPickerSliderInnerThumbWidth/Height`。 |
| 棋盘格 | 4 DIP 方格，`SystemListLowColor`（浅色 10% 黑、深色 10% 白）叠在画布上 | `ColorHelpers.cpp` 的 `CheckerSize`、模板 `CheckerColorBrush`。 |
| 取色面选框 | 16 DIP，2 DIP 白 / 黑描边；按住拖动时保持 16 DIP（不采用 WinUI 的 48 DIP 按下放大）；悬停时选框不透明度 0.8；键盘焦点外圈再扩 2 DIP、2 DIP 描边 | `ColorSpectrum.xaml` 的 `SelectionEllipsePanel`、`PointerOver` / `PressedLarge` / `FocusStates`；按住不放大是按用户反馈做的有意偏差。 |
| More 按钮 | 右对齐，最小 120 × 32 DIP；文字 + 8 DIP 间距 + 12 DIP 图标；行下间距 12 DIP | `MoreEntriesPanel Margin="0,0,0,12"`、`MoreButton MinWidth=120 MinHeight=32`、`FontIcon FontSize=12 Margin="8,0,0,0"`。 |
| 文本网格 | 两列 `* 5 *`；下拉框宽 120；通道字段宽 120、最长 3 位、上距 12 DIP；标签间距 8 DIP | `TextEntryGrid` 列定义、`ColorRepresentationComboBox Width=120`、各 `TextBox Width=120 MaxLength=3 Margin="0,12,0,0"`。 |
| Opacity 字段 | 宽 120，最长 4 位，显示 `NN%` | `AlphaTextBox Width=120 MaxLength=4`。 |
| Hex 字段 | 宽 132，右对齐；启用 Alpha 时最长 9 位；通道输入隐藏时移到第 0 列左对齐 | `HexTextBox Width=132 MaxLength=7/9`、`ColorChannelTextInputCollapsed` 视觉状态。 |
| 字体 | 正文 14 DIP | 模板继承的正文样式。 |
| 取色面描边 / 预览描边 | `ControlStrokeColorDefaultBrush`：浅色约 6% 黑、深色约 7% 白；高对比度用 `ink` | `ColorPickerBorderBrush` → `picker_border()`。 |
| 滑块圆盘 | 填 `ControlFillColorDefault`（浅 `#FFFFFF`、深 `#454545`），描边 `SliderThumbBorderBrush`（浅 15/255 黑、深 24/255 白） | 模板 `SliderOuterThumbBackground`、`SliderThumbBorderBrush`。 |
| 滑块内点 | 静止 / 按下 `ink`；悬停 `muted`；禁用 `disabled_text` | `ColorPickerSliderThumbBackground` 的 Normal / PointerOver / Pressed / Disabled 状态。 |
| 禁用配色 | 标签与字段走 `disabled_text`，预览与滑块仍显示当前颜色 | 文本与标签由 TextBox 自身的禁用配色接管。 |

高对比度预览下，取色面与预览边框改用 `ink`，其它配色由主题的 `Palette` 给出。

## 状态与交互

### 受控颜色

`color` 是最终依据。每次内部编辑先按候选颜色渲染并调用 `change(c)`，随后立即读回 `color`：

- 读回等于 `c`：接受这次编辑，并把它记为新的确认状态。
- 读回仍是修改前的确认颜色：视为拒绝，恢复原颜色与编辑前的 HSV / alpha，包括灰色时记住的色相。
- 读回既不是 `c` 也不是原颜色：视为调用方修正，采用读回的颜色并从它继续编辑。

调用方可以在 `change` 里同步写回，也可以之后才更新 `color`；延迟写回由 `color` 的 effect 采用。读回灰色或黑色时，RGB 无法表达的色相（灰色）或饱和度（黑色）沿用之前的记忆。文本字段失焦时的回滚也回到最近一次确认状态。

### 取色面

- 方盒（Box）：横轴是色相 0–359（左→右），纵轴是饱和度（上 100% → 下 0%），永远按满明度画。底层是 7 个色相停靠点的线性渐变，上层是白到透明的线性渐变。
- 圆环（Ring）：色相沿圆周顺时针从右侧（0°）起算，饱和度是到圆心的距离比例（圆心 0 → 边缘 1）。底层是圆锥渐变，上层是圆心白到边缘透明的径向渐变，裁成圆形。
- 按下即跳到指针位置并聚焦取色面，按住拖动持续更新；选框始终 16 DIP，按住时不放大，悬停时选框不透明度 0.8。
- 选框描边颜色按显示颜色的相对亮度选择：浅色 → 选框白、焦点圈黑；深色 → 选框黑、焦点圈白。焦点圈只随键盘焦点可见（`group-focus-visible`）。
- 键盘：`←` / `→` 改色相（−1 / +1），`↑` / `↓` 改饱和度（+0.01 / −0.01）；`Ctrl` 时为大步（30° / 0.10）。到达边界时回绕（359 → 0）。取色面不响应 `Home` / `End` / `PageUp` / `PageDown`。

### 明度 / Alpha 滑块

- 点击轨道直接跳到指针位置，拖动跟随；行程等于轨长 − 18 DIP（滑块盒完整留在轨道内）。
- 明度轨道是 `HSV(h, s, 0) → HSV(h, s, 1)` 的横向渐变；Alpha 轨道是 `HSV(h, s, v, 0) → HSV(h, s, v, 1)`，下面叠棋盘格。
- 键盘：`→` / `↑` 加 0.01，`←` / `↓` 减 0.01；`Ctrl` 时步长 0.1；`PageUp` / `PageDown` ±0.1，`Home` / `End` 到 0 / 1；不环绕（夹在边界）。
- 辅助技术的 `increment` / `decrement` 动作按 0.01 步进。禁用时不响应指针、键盘与辅助技术动作。

### 文本字段

- 通道下拉框在 `RGB` 与 `HSV` 之间切换；面板只显示选中的那一组（Red / Green / Blue，或 Hue / Saturation / Value）。
- 合法输入即时生效：RGB 0–255、Hue 0–359、Saturation / Value 0–100。每敲一个合法前缀就按该值改色（例如 `300` 的 `3`、`30` 有效，`300` 越界停在最后合法值 `30`）。
- Opacity 接受 0–100，末尾 `%` 可写可不写；失去焦点时规范为 `NN%`。
- Hex 缺 `#` 时自动补上；未启用 Alpha 时为 6 位 `#RRGGBB` 并把 alpha 置 1；启用 Alpha 时为 8 位 `#AARRGGBB`。
- 非法文本保留在字段里直到焦点离开整个文本网格，然后整体回滚到最近一次合法值并规范化所有字段（WinUI 的 `LostFocus` 行为）。改动某个通道时只重写其它字段，正在输入的字段保持原样。
- 隐藏通道输入时 Hex 字段移到第一列左对齐（`ColorChannelTextInputCollapsed`）；隐藏 Hex 只隐藏 Hex；隐藏通道不会隐藏 Opacity。

### More 按钮

- `is_more_button_visible` 为真时文本网格折叠在 `More` 按钮后面（默认 `is_more_button_visible=false`，文本网格直接显示）。
- 点击或 `Enter` / `Space` 切换展开；标签在 `More` / `Less` 间切换，12 DIP 的 `chevron_down` / `chevron_up` 图标随之翻转。按钮可聚焦，role 为 Button。
- 展开状态是内部状态，`is_more_button_visible` 变回 false 时文本网格重新常显。

## 无障碍

| 元素 | Role | Name | Value / Actions |
| --- | --- | --- | --- |
| 取色面 | `Adjustable` | `Color spectrum` | min 0、max 359、now 色相；文本 `Hue N, Saturation N%, Value N%` |
| 明度滑块 | `Adjustable` | `Value` | min 0、max 100、now `v×100`；文本 `N%`；`increment` / `decrement` |
| Alpha 滑块 | `Adjustable` | `Opacity` | 同上 |
| 通道下拉框 | ComboBox | `Color representation` | RGB / HSV |
| 通道字段 | Edit | `Red` / `Green` / `Blue` / `Hue` / `Saturation` / `Value` / `Opacity` / `Hex` | 当前文本 |
| More 按钮 | Button | `More` / `Less` | — |

文本框用 `TextBoxSettings::accessibility_label` 指定名称，因为字段旁的中文式标签不在控件自己的标题里。

## 动效

WinUI 的 `ColorSpectrum.xaml`、`ColorPicker.xaml` 与 `ColorPickerSlider` 模板里没有 Storyboard 或 `BrushTransition`：悬停不透明度 0.8、滑块内点的悬停 / 按下配色都是即时状态切换。本实现同样不加过渡，并按用户反馈让选框在按住时保持 16 DIP（不采用 WinUI 的 48 DIP `PressedLarge`）；`--reduced-motion` 与普通模式画面相同，探针在改色 250 ms 后抓帧与改色后立即抓帧逐字节相等，作为「没有遗留过渡帧」的证据。

## 已知偏差

- 取色面选框在鼠标按住 / 拖动时保持 16 DIP，不采用 WinUI `PressedLarge` 的 48 DIP 放大（按用户反馈）；悬停不透明度 0.8 保留。
- 不提供 `Orientation=Horizontal`、`ColorSpectrumComponents`（HueSaturation 以外的组合）、`MinHue` / `MaxHue` 等颜色分量范围属性。
- WinUI 的 ColorSpectrum 在获得焦点时显示取色名 tooltip；本实现未加该 tooltip，取色面的无障碍 Value 已给出 HSV。
- WinUI 的 `ColorPickerSlider` 在 `Ctrl` 下的大步、取色面在 `Ctrl` 下的 30° / 0.10 步长来自上游 `IncrementColorChannel` 的默认值，公开源码未直接给出，这里取常见值并已由探针验证方向与回绕。
- WinUI 在 Opacity 字段里输入时若缺少 `%` 会在光标前追加 `%`；NSH 的文本编辑在程序改写文本时保持旧光标位置，因此这里保留原始文本，失去焦点时才补成 `NN%`。
- 文本框的非法文本回滚以整个文本网格失焦为边界（`on_focus_out`），不是每个字段各自的 `LostFocus`；在字段间用 Tab 移动不会立即规范中间文本。
- Hex 八位格式沿用 WinUI 的 `#AARRGGBB`；启用 Alpha 时输入 6 位 Hex 会把高两位当作 alpha（`#RRGGBB` 于是成为 alpha 0），这是与 WinUI `HexToRgba` 相同的取舍。
- 棋盘格按 4 DIP 方格绘制；WinUI 在运行时生成位图，格子大小并非模板里的公开常量。
- 未实现 `ColorPicker` 的 WinUI 事件参数结构；`change` 只给新颜色。调用方在回调里不写回 `color` 即视为拒绝；之后再写回该颜色也会被采用。

## 验证

[`smoke_color_picker.py`](../../scripts/windows/smoke_color_picker.py) 在真实窗口里覆盖（只向自己的窗口 PostMessage + UIA，不移动系统鼠标、不抢前台）：

- 几何：取色面 256 DIP 方形、预览 44 DIP、明度滑块宽 312 DIP 并在取色面下 16 DIP、文本网格行列位置、选项列宽 264 DIP 与卡片边框。
- 初始状态：取色面、Value 滑块、RGB 下拉框、Red / Green / Blue、Hex `#FFFFFF` 存在；More 按钮、Opacity 滑块与字段不存在；两个 Alpha 复选框存在但禁用。
- 指针：取色面点击 / 拖动、明度滑块点击跳值、按住时选框保持 16 DIP（不放大）、预览与右侧矩形同色。
- 键盘：取色面方向键改色相 / 饱和度与边界回绕、明度滑块方向键 / PageUp / PageDown / Home / End。
- 文本：RGB 合法 / 越界前缀、Hue / Saturation / Value 修改、Hex 补 `#`、RGB↔HSV 切换、非法文本失焦回滚。
- Alpha：启用后 Opacity 滑块与字段出现、Hex 变 `#AARRGGBB`、滑块改 alpha 后预览与矩形按 alpha 混合、`NN%` 规范、两个 Alpha 开关各自独立、禁用后回到六位并保留 alpha。
- 可见性：逐个开关通道输入、Hex 输入、明度滑块、取色面、预览、More 按钮后的 UIA 树与画面。
- More：展开 / 收起，标签与箭头翻转，文本网格出现 / 消失。
- Ring：圆形渐变与选框位置、圆心 / 右侧 / 上方取色、点击后回 Box。
- 禁用：`--probe-disabled` 样张下控件不可聚焦、指针与键盘不改色。
- 外观：light / dark / high-contrast-preview / reduced-motion 四组，检查画布与选项列颜色、取色后面板像素，并在 250 ms 后确认没有过渡帧。

输出截图与 UIA 快照写到 `target/probe/color-picker/`（可用 `--out` 指定）。Rust 侧 `cargo test -p fluent-nsh --lib color_picker` 覆盖 RGB↔HSV 往返、十六进制格式化与解析、数值解析、通道回绕与选框明暗判定，以及受控状态回滚（拒绝写回、外部修正、延迟写回、灰色 / 黑色的色相与饱和度记忆）。

## 用法

```rust
use fluent_nsh::{ColorPickerSettings, ColorSpectrumShape, fluent_color_picker};
use nsh_core::Rgba;

// 一个信号同时驱动取色器和展示色块。
let color = signal(Rgba { r: 1.0, g: 1.0, b: 1.0, a: 1.0 });
let picker = fluent_color_picker(color, ColorPickerSettings::new(), move |next| color.set(next));
let swatch = view().h(px(100.0)).w_full().bg(move || color.get().to_hsla());

// 圆环、可展开文本、带 Alpha 与旧颜色预览。
let alpha = signal(false);
let settings = ColorPickerSettings::new()
    .spectrum_shape(ColorSpectrumShape::Ring)
    .is_more_button_visible(true)
    .alpha_enabled(alpha)
    .previous_color(Prop::from(Some(Rgba { r: 0.2, g: 0.4, b: 0.8, a: 1.0 })));
fluent_color_picker(color, settings, move |next| color.set(next));
```
