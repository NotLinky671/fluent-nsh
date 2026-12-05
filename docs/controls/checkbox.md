# CheckBox

对应 WinUI 的 `CheckBox`（`CheckBox_themeresources.xaml`）。三态：未选、选中、混合。唯一动效是勾的描边画入与抹除，复刻官方 `AnimatedAcceptVisualSource` 的 Lottie 时间轴；填充、边框与文字颜色都是即时切换。外观取值依据见[WinUI 样式规范](../winui-style-guide.md)，逐项像素证据见[Windows 验证记录](../validation-windows.md)。源码在 [`src/controls/checkbox.rs`](../../src/controls/checkbox.rs) 与 [`src/controls.rs`](../../src/controls.rs)，回归在 [`scripts/windows/smoke_checkbox_specimen.py`](../../scripts/windows/smoke_checkbox_specimen.py)。

## 入口与参数

### `fluent_checkbox`

```rust
fluent_checkbox(
    label: &'static str,
    state: impl Into<Prop<CheckboxState>>,
    disabled: impl Into<Prop<bool>>,
    change: impl Fn(CheckboxState) + 'static,
) -> impl IntoElement
```

| 参数 | 类型 | 说明 |
| --- | --- | --- |
| `label` | `&'static str` | 标记右侧的文字。可访问名称由原生复选框节点暴露，文字本身对辅助技术隐藏。 |
| `state` | `impl Into<Prop<CheckboxState>>` | 三态的唯一真相。传常量或响应式值；组件自己不改状态，只在激活时回调请求的目标状态。 |
| `disabled` | `impl Into<Prop<bool>>` | 可传 `bool` 或响应式值。禁用时使用独立配色，不响应悬停、按压、键盘或辅助技术激活。 |
| `change` | `impl Fn(CheckboxState) + 'static` | 激活回调，载荷是请求的目标状态：未选请求 `Checked`，选中请求 `Unchecked`，混合态请求 `Checked`。 |

返回不透明元素，宽度按 WinUI 的 `HorizontalAlignment="Left"` 取内容宽并受容器约束（`min-width: 120`、`max-width: 100%`）。要把长标签限制在固定宽度，外面套一层固定宽容器，例如 `view().w(px(260.0))`。

### `CheckboxState`

| 变体 | 对应 WinUI 状态 | 说明 |
| --- | --- | --- |
| `Unchecked`（默认） | `Unchecked` | 空框。 |
| `Checked` | `Checked` | 强调色填充与白勾。 |
| `Mixed` | `Indeterminate` | 强调色填充与一条横线；再激活一次请求 `Checked`。 |

## 样式默认值

| 项 | 值 | 依据 |
| --- | --- | --- |
| 标记框 | 20 × 20 DIP | 模板 `CheckBoxSize`。 |
| 圆角 | 4 DIP（`ControlCornerRadius`） | 模板 `CornerRadius`。 |
| 边框 | 1 DIP | 模板 `CheckBoxBorderThickness`。 |
| 勾描边 | 1.225 DIP、圆头端点 | Lottie 路径线宽 4.0 经 0.7 精灵缩放、1.05 预合成缩放与 20/48 版面缩放折算。 |
| 行最小高度 | 32 DIP | 模板 `CheckBoxHeight`。 |
| 行最小宽度 | 120 DIP | 模板 `CheckBoxMinWidth`。 |
| 最大宽度 | 容器宽度（`max-width: 100%`） | 模板列宽为 `Auto`，行随内容并在容器内换行。 |
| 内边距 | 标记 0，文字左 8 / 上 5 DIP | 模板 `CheckBoxPadding="8,5,0,0"` 落在内容呈现器上。 |
| 间距 | 8 DIP | 模板两列之间的 `CheckBoxPadding` 左值。 |
| 字号 | 14 DIP | 模板继承的正文样式。 |
| 对齐 | 行顶对齐，标记垂直居中，文字顶部对齐 | 模板 `VerticalAlignment="Center"` 的标记格与 `VerticalContentAlignment="Top"` 的内容。 |
| 勾画入 | 316.7 ms（19 帧 @ 60 fps），`cubic-bezier(0.55, 0, 0, 1)` | Lottie 标记 `NormalOffToNormalOn` 的 `TrimEnd` 0→1。 |
| 勾抹除 | 66.7 ms（4 帧 @ 60 fps），`cubic-bezier(0.167, 0.167, 0.833, 0.833)` | Lottie 标记 `NormalOnToNormalOff` 的 `TrimStart` 0→1。 |
| 混合态切换 | 即时 | Lottie 没有从 `Indeterminate` 出发的过渡段，官方同样瞬切。 |
| 焦点环 | 外描边 2 DIP，偏移 2 DIP，颜色 `ink`（高对比度用 `focus`） | 系统焦点视觉的本地等价实现。 |

应用启用减少动效时，勾直接落在目标姿态。

## 状态矩阵

填充是半透明层或强调色，最终颜色取决于背后底色。下表同时给令牌与合成值：浅色按页面 `#F3F3F3`、深色按 `#202020`。

| 状态 | 静止 | 悬停 | 按下 | 禁用 |
| --- | --- | --- | --- | --- |
| 未选 | `ControlAltFillColorSecondary`<br>浅 `#06000000` → 237<br>深 `#19000000` → 29 | `ControlAltFillColorTertiary`<br>浅 `#0F000000` → 229<br>深 `#0BFFFFFF` → 42 | `ControlAltFillColorQuarternary`<br>浅 `#18000000` → 220<br>深 `#12FFFFFF` → 48 | `ControlAltFillColorDisabled`<br>透明 |
| 选中 / 混合 | `AccentFillColorDefault`<br>浅 `#0067C0` → (0, 103, 192)<br>深 `#4CC2FF` → (76, 194, 255) | `AccentFillColorSecondary`<br>90% 不透明度 → (24, 117, 197)<br>深 → (72, 178, 233) | `AccentFillColorTertiary`<br>80% 不透明度 → (49, 131, 202)<br>深 → (67, 162, 210) | `AccentFillColorDisabled`<br>浅 `#37000000` → 191<br>深 `#28FFFFFF` → 67 |

未选描边用 `ControlStrongStrokeColorDefault`，悬停同值，按下与禁用切到 `ControlStrongStrokeColorDisabled`。选中与混合态的描边与填充同色，因此看不出边框；禁用时填充仍用 `AccentFillColorDisabled`，但描边切到 `ControlStrongStrokeColorDisabled`，深色下能看出这一圈。

勾的颜色：

| 状态 | 静止 | 按下 | 禁用 |
| --- | --- | --- | --- |
| 选中勾 | `TextOnAccentFillColorPrimary`<br>浅白、深黑 | `TextOnAccentFillColorSecondary`<br>浅 `#B3FFFFFF`、深 `#80000000` | `TextOnAccentFillColorDisabled`<br>`#FFFFFF` / `#87FFFFFF` |
| 混合线 | 同选中勾 | 同选中勾（换成 `TextOnAccentFillColorSecondary`） | 同选中勾 |

普通主题的文字在静止、悬停、按下都保持 `TextFillColorPrimary`，禁用切到 `TextFillColorDisabled`（浅 `#5C000000` / 深 `#5DFFFFFF`）。悬停与按压只改标记框，普通主题的行本身不画背景。

## 边框

| 状态 | 未选 | 选中 / 混合 | 高对比度 |
| --- | --- | --- | --- |
| 静止 | `ControlStrongStrokeColorDefault` 1 DIP | 与填充同色 | 未选用 ButtonText，选中用 Highlight |
| 悬停 | 同静止 | 与悬停填充同色 | 未选用 Highlight |
| 按下 | `ControlStrongStrokeColorDisabled` | 与按下填充同色 | 未选用 Highlight |
| 禁用 | `ControlStrongStrokeColorDisabled` | `ControlStrongStrokeColorDisabled` | 用 GrayText |

高对比度下行背景为 Window；未选和选中的启用标签用 ButtonText，混合标签用 WindowText，禁用标签用 GrayText。标记框的静止／悬停／按下填充分别是：未选 ButtonFace／HighlightText／Highlight；选中 Highlight／ButtonText／ButtonFace；混合 Highlight／HighlightText／Highlight。混合框三个启用态的描边均是 Highlight；悬停横线也用 Highlight。禁用时，描边统一为 GrayText，未选填充为 Window，选中或混合填充为 GrayText，勾和横线用 Window。

## 动画

官方的勾不是颜色或尺寸过渡，而是一段 Lottie 的路径 `trim`：两段直线路径从 A 角经顶点画到 C 角，画入时 `TrimEnd` 从 0 走到 1，抹除时 `TrimStart` 从 0 走到 1。本实现把路径折算成两段圆头直线（5.63 与 10.07 DIP 的胶囊，夹角 45° 与 −45.26°），每段拆成"锚在起点、向右展开"与"锚在终点、向左收起"两个元素，用两个 `AnimatedValue` 驱动 `ScaleX`：

- 画入：前段先长完（33.2% 进度），后段接着长完，共 19 帧、316.7 ms。
- 抹除：从 A 角开始擦掉短段，再从顶点擦到 C 角，共 4 帧、66.7 ms。
- 连续激活时，通常等当前段播完再按顺序回放，最多排队 4 段；队列满时，新请求会促使最早的等待段立刻开始。
- 混合态进入或退出时，中止当前段、清空队列并立即落位，避免勾和横线同屏。纯指针态变化不排队。

## 已知偏差

- 勾的几何是折算后的直线段近似，不是逐帧贝塞尔路径；两端是圆头，线宽 1.225 DIP，与官方观感一致但像素级不完全相同。
- 仍沿用 NSH 的既有激活约定（Space／Enter、指针与辅助技术；Mixed → Checked），不复制 WinUI 的原生 `IsThreeState` 循环、默认忽略 Enter 或小键盘加减键设值。NSH 按下时由组样式表现，勾画入统一用 19 帧，不区分 WinUI 的 PressedOff → PressedOn 9 帧标记。
- 焦点使用 Fluent NSH 共用焦点环，不逐像素复制 WinUI 系统焦点的横纵边距。
- 系统强调色的动态读取待实现，沿用 `#0067C0` 与 `#4CC2FF`。
- 文字只统一到 14 DIP 与 `TextFillColorPrimary`，没有复制模板里完整的 `ControlContentThemeFontSize` 排版细节。
- 标签是 `&'static str`，不支持运行时生成的字符串。
- 半透明填充的合成依赖背后底色；放在带色背景上会有偏差。

## 验证

[独立 CheckBox 探针](../../scripts/windows/smoke_checkbox_specimen.py)覆盖两态与三态的切换、混合态中断正在画入的勾及离开混合态、Space 与 UI Automation Toggle、三条禁用标记不被激活、260 DIP 容器内的换行与标记居中、真实鼠标下的悬停与按压填充深浅、勾画入/抹除的分帧证据（按白色墨迹像素计数）、减少动效时直接落位，以及高对比度预览里的页面底色、ButtonText 描边、混合态悬停的 Highlight 描边和横线、GrayText 禁用底板。四张截图（浅色、深色、高对比度、减少动效）落在 `target/windows-checkbox-specimen/`。环境和结果见[Windows 验证记录](../validation-windows.md)。

## 用法

```rust
// 两态：状态由调用方持有，回调只给出请求的目标状态
let accepted = signal(false);
let state = computed(move || {
    if accepted.get() { CheckboxState::Checked } else { CheckboxState::Unchecked }
});
fluent_checkbox("I accept the terms", state, false, move |next| {
    accepted.set(next == CheckboxState::Checked);
});

// 混合态：调用方把 Mixed 作为独立值维护
let chosen = signal(CheckboxState::Unchecked);
fluent_checkbox("Select all", chosen, false, move |next| chosen.set(next));

// 禁用
fluent_checkbox("Unavailable option", CheckboxState::Checked, true, |_| {});

// 长标签在固定宽度容器里换行，标记保持垂直居中
view().w(px(260.0)).child(fluent_checkbox(
    "A label that needs more than one line to fit the column",
    state,
    false,
    move |next| accepted.set(next == CheckboxState::Checked),
));
```
