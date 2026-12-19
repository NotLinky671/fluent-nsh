# SplitButton 与 ToggleSplitButton

WinUI 的 SplitButton 把一次操作和一个菜单拆成左右两半：左半承载内容并执行动作，右半只负责展开 Flyout。它继承 `ContentControl` 而不是 `Button`，两半是模板里两个独立的 Button，控件本身只保留一个 Tab 停靠点。本库的 `fluent_split_button` 采用同样的外观、单焦点和开合模型，菜单由 NSH `Menu` 承载。

`ToggleSplitButton` 在 SplitButton 上增加一个布尔勾选态：主半既切换勾选，也执行点击回调；勾选时整体改用强调色按钮，并向无障碍树暴露 Toggle 状态。本库以 `fluent_toggle_split_button` 与 `fluent_toggle_split_button_with` 提供这一变体。

## 上游出处

框架按 WinUI 3 1.5 稳定分支的提交 `144a053` 核对。Gallery 示例按仓库固定的 `6da9e3a` 核对。

| 来源 | 核对结果 |
| --- | --- |
| [SplitButton IDL](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/SplitButton/SplitButton.idl) | `SplitButton : ContentControl`，属性为 `Flyout`、`Command`、`CommandParameter`，事件 `Click`。`ToggleSplitButton : SplitButton` 另加 `IsChecked` 与 `IsCheckedChanged`；本库两种都实现。 |
| [控件实现](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/SplitButton/SplitButton.cpp) · [Toggle 增量](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/SplitButton/ToggleSplitButton.cpp) | 从模板取 `PrimaryButton` 与 `SecondaryButton` 两个 Button，分别接点击、指针状态与 Flyout 开关；只有主半执行 Command。键盘用 Space／Enter 激活主半，F4 与 Alt+Down 打开 Flyout。Toggle 版本在主半点击时先 `Toggle()`、再走基类的 `OnClickPrimary`，并按 `IsChecked` 切换视觉状态与 ToggleState。 |
| [自动化 peer](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/SplitButton/SplitButtonAutomationPeer.cpp) | 角色为 `SplitButton`，提供 ExpandCollapse 与 Invoke；展开状态跟随 Flyout。Toggle 版本改为 ExpandCollapse + Toggle，`Toggle()` 委托给控件的 `Toggle()`。 |
| [默认模板](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/SplitButton/SplitButton.xaml) · [主题资源](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/SplitButton/SplitButton_themeresources.xaml) | 两列加 1 DIP 分隔线，固定 35 DIP 次半；16 个公共视觉状态加 2 个次半位置状态；其中 7 个 `Checked*` 状态覆盖勾选、悬停、按下与展开；浅色、深色与高对比度各一套令牌。ToggleSplitButton 复用同一模板，只换 `BasedOn` 样式目标。 |
| [Microsoft Learn 使用说明](https://learn.microsoft.com/windows/apps/design/controls/buttons#create-a-split-button) · [WinUI Gallery 示例](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/SplitButton/SplitButtonPage.xaml) · [Toggle 示例](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/ToggleSplitButton/ToggleSplitButtonPage.xaml) | SplitButton 的典型用法是主半应用当前选项、Flyout 里换选项；Gallery 用颜色选择器演示。ToggleSplitButton 用列表图标按钮控制 `RichEditBox` 的项目符号／罗马数字列表：主半开关格式，Flyout 里两个按钮换列表类型。 |

## 视觉规格

模板根是 `Grid`，列为 `*`、`1`、`35`：主半按内容测量，但最小 35 DIP；次半固定 35 DIP。控件自身没有固定高度，由内层 Button 撑到 32 DIP。

| 项 | 源码规格 |
| --- | --- |
| 高度 | 32 DIP（内层 Button 的最小高度），实测主半内容为「Green」时整体 97.33 DIP 宽 |
| 列宽 | 主半 `MinWidth=35`，分隔线 1.5 DIP，次半 `Width=35` |
| 内边距 | 根样式 `SplitButtonPadding` 为 11／6／11／7 DIP，转交给主半 Button |
| 圆角 | `ControlCornerRadius` 为 4 DIP，由根 Grid 裁剪；两半各自只保留外侧两角 |
| 边框 | `SplitButtonBorderThemeThickness` 为 1 DIP；主半取上／左／下，次半取上／右／下，分隔线列没有外侧描边 |
| 填充 | `SplitButtonBackground` 系列，与普通按钮同一套 `ControlFillColor` 令牌 |
| 前景 | 主半正文 `SplitButtonForeground`；次半 chevron 取 `SplitButtonForegroundSecondary` |
| Chevron | 12 × 12 DIP 的 `AnimatedIcon`，靠右，右侧留 12 DIP；回退为 `U+E96E`，字号 8 DIP |
| 填充过渡 | 83 ms `BrushTransition`，与 Button 一致 |
| 键盘焦点 | `UseSystemFocusVisuals="True"`、`FocusVisualMargin="-1"` |

高对比度下背景取系统 `ButtonFace`／`Highlight` 系列，描边取系统色对；禁用时填充与前景一起降级，勾选态未被引用的禁用令牌留在资源里。

## 状态矩阵

模板按「主半」「次半」「整体」三组状态组合。鼠标悬停和按下只影响指针所在的一半；Flyout 展开时两半一起进入按下态；键盘或触屏按下时次半会跨满三列（`SecondaryButtonSpan`），因此看不出是哪一半被按。

| 状态 | 填充 | 边框 | 前景 |
| --- | --- | --- | --- |
| 静止 | `ControlFillColorDefault` | `ControlElevationBorderBrush`（顶部柔、底部硬） | 正文 `TextFillColorPrimary`，chevron `TextFillColorSecondary` |
| 悬停主半 | 主半 `ControlFillColorSecondary`，次半保持静止 | 不变（模板里次级悬停的描边赋值打在 `BorderThickness=0` 的按钮上，实际不可见） | 正文不变 |
| 悬停次半 | 次半 `ControlFillColorSecondary` | 不变 | chevron 保持次级色 |
| 按下 | 指针所在的一半 `ControlFillColorTertiary` | 两半描边一起变 `ControlStrokeColorDefault` | 按下的一半换次级文本色 |
| 展开 | 两半 `ControlFillColorTertiary` | 两半 `ControlStrokeColorDefault` | 两半次级文本色 |
| 禁用 | `ControlFillColorDisabled` | 透明或禁用描边 | `TextFillColorDisabled` |
| 勾选静止 | 两半 `SplitButtonBackgroundChecked`（强调色填充） | `AccentControlElevationBorderBrush`（两端都偏暗） | 两半 `TextOnAccentFillColorPrimary` |
| 勾选悬停／按下 | 勾选填充的 `PointerOver`／`Pressed` 变体 | 保持勾选描边 | `TextOnAccentFillColorPrimary`／`TextOnAccentFillColorSecondary` |
| 勾选展开 | 两半强调色按下填充 | 描边变透明（`BorderBrushCheckedPressed`） | 两半 `TextOnAccentFillColorSecondary` |

勾选态与禁用态在同一个 VisualStateGroup 里，状态名互斥：`Disabled` 会覆盖 `Checked`，因此禁用时回到中性禁用填充，而不是保留强调色。本库按同一优先级处理。

本库把上表收敛为：填充 `control_fill`／`control_fill_hover`／`control_fill_pressed`／`control_fill_disabled`，描边 `CONTROL_EDGE` 顶边加 `CONTROL_EDGE_STRONG` 底边（深色翻转，按下与禁用时压平为柔色），分隔线与外框同色。主题里没有为分隔线单独建令牌：WinUI 的 `ControlStrokeColorDefault` 比 `CONTROL_EDGE` 更浅，但本库的按钮外框本来就用 `CONTROL_EDGE`，同色拼接比分两套更接近实机观感。Chevron 悬停时从 `muted` 提到 `ink_tertiary`，与 DropDownButton 的处理一致；WinUI 的次半前景在悬停时不变，这是本库的可见差异。

勾选时两半改用 `accent_fill`／`accent_fill_hover`／`accent_fill_pressed`，描边取 `ACCENT_EDGE`（上、外侧）与 `ACCENT_EDGE_STRONG`（底边），前景取 `on_accent`／`on_accent_pressed`，分隔线把 `#37000000`（`ON_ACCENT_DIVIDER`，两端一致）叠在当前的强调填充上：官方模板里 `PrimaryBackgroundGrid` 横跨主半与分隔线列，半透明令牌必须压在强调色上才是深蓝而不是页面灰；主半悬停／按下与菜单展开时底色随之换成对应强调色，次半悬停不改变分隔线。高对比度下分隔线和可见描边用 `palette.border`；静止用 `Highlight`／`HighlightText`，悬停用 `ButtonText`／`ButtonFace`，按下用 `ButtonFace`／`ButtonText`（先填充后前景）。键盘按住和菜单展开时，两半同时换填充与前景。勾选态的描边在按下时保留，Flyout 展开时变透明；禁用态优先于勾选态，回到中性禁用外观。勾选与未勾选共用同一套 `split_half` 几何，勾选切换只改变填充、描边与前景的令牌，不重排。悬停与按下的填充按当前勾选态动态解析，取消勾选后不会残留强调色。分隔线是主半填充的子视图，起止与填充一致，不会越过上下 1 DIP 描边而在按钮外露出一截；因此它的底色也自动跟随主半的悬停与按下状态。分隔线的颜色与填充共用同一条 83 ms 线性过渡：取消勾选时浅色令牌不会在强调色尚未退去前抢先落下，避免闪出一道浅色线；减少动效下直接切换。

## 菜单

菜单复用 [DropDownButton](drop-down-button.md) 的锚定弹层：触发器下方 4 DIP、左沿对齐、桌面最小宽 98 DIP、单行 27 DIP、In-app Acrylic、250 ms 裁剪滑入与 83 ms 淡出。宽度、行高、材质与阴影的推导不再重复。WinUI 的 SplitButton 固定用 `BottomEdgeAlignedLeft` 打开 Flyout，Flyout 自己的 `Placement` 被忽略；本库优先在触发器下方左对齐；下方空间不足而上方可容纳时，由 NSH 翻到上方。

## 交互与无障碍

- 整个控件是一个 Tab 停靠点。两半不进入 Tab 顺序，也不出现在 UI Automation 树里；`SplitButtonAutomationPeer` 同样报告零个子节点，次半的按钮只由控件内部的自动化名称「More Options」标记。
- 指针：按主半执行动作，按次半展开菜单。触屏长按不触发独立的上下文菜单，松手仍按所在半边执行；系统取消手势时清除按下样式。菜单展开时点外部只收起菜单，不会穿透到下面的控件。
- 键盘：Enter 和 Space 按住时两半都显示按下样式，匹配的松键只执行一次主操作；重复按键不执行，失焦或中途禁用会取消。F4 与 Alt+Down 展开菜单，附带 Ctrl、Shift、Cmd 或 AltGr 时不触发展开；Escape 收起并把焦点送回控件。
- 无障碍：NSH 以 `Button` 角色暴露一个节点，名称为可见文字。UIA Invoke 执行主操作，Expand／Collapse 只改变菜单开合（受控时由调用方确认）。ToggleSplitButton 额外暴露 `pressed`，Windows 上映射为 TogglePattern；勾选按钮不再提供 InvokePattern，`TogglePattern.Toggle` 只提出新的勾选值、不调用 `press`，与 WinUI 的 `ToggleSplitButtonAutomationPeer` 一致；主半指针与键盘激活仍先切换、再报告点击。禁用时 `IsEnabled` 为 false，Tab 跳过，指针和 UIA 不触发动作；`IsKeyboardFocusable` 仍可能为 true，这是 NSH 对此角色的报告方式。
- 没有 `Command` 抽象：主半接收 `press` 回调，是否禁用由调用方通过 `disabled` 表达。WinUI 的 `CanExecute=false` 只禁用主半、控件仍可获得焦点并响应键盘，本库不复制这种半禁用状态。

## 上游行为核对

以下结论来自源码与 WinUI 自身的 InteractionTests，未在本机运行 WinUI Gallery：

- `AccessibilityTest` 断言 `splitButton.Children.Count == 0`，主半与次半都标 `AccessibilityView="Raw"`；给控件设 `AutomationProperties.Name` 后，UIA 只看到控件本身。
- `KeyboardTest` 覆盖 Space 点击、Alt+Down 打开、Escape 关闭、F4 打开；`CommandTest` 覆盖点击、Space、Enter 和 UIA Invoke 各执行一次命令，`CanExecute=false` 时命令不执行，注释写的是「禁用主半」。
- `BasicInteractionTest` 在菜单展开时再点按钮，只断言菜单关闭，没有断言这次点击是否同时触发主半，所以「展开态点击是否穿透」在上游也没有被锁定。
- `TouchTest` 在 23H2 上被排除；源码里触屏只走 `SecondaryButtonSpan` 与按下态，定义文档所说「触屏时两半都打开 Flyout」在实现里找不到对应分支，是本库不照搬的一条。
- 已知问题：[#2064](https://github.com/microsoft/microsoft-ui-xaml/issues/2064) 两半的自动化名称无法单独设置，[#6502](https://github.com/microsoft/microsoft-ui-xaml/issues/6502) 页面跳转用 Enter 时会误触自动聚焦的 SplitButton。

## 本库实现

### 入口与参数

| 参数 | 类型 | 说明 |
| --- | --- | --- |
| `label` | `impl Into<Prop<SharedString>>` | 主半文字，同时作为可访问名称。响应式。 |
| `disabled` | `impl Into<Prop<bool>>` | 整体禁用：两半不响应指针、Tab 跳过、UIA 报 `IsEnabled=false`。 |
| `open` | `impl Into<Prop<Option<bool>>>` | 受控开合。`None` 表示由组件自己维护。 |
| `default_open` | `bool` | 非受控时的初始状态，只在首次渲染使用。 |
| `on_open_change` | `impl Fn(bool) + 'static` | 沿用[菜单开合规则](drop-down-button.md#菜单开合)：重复目标不通知，受控拒绝后可重试，回调返回后再判断是否写回本地。 |
| `press` | `impl Fn() + 'static` | 主半的激活回调。指针点击、Enter／Space 松键与 UIA Invoke 都走这里，菜单不会自动收起。 |
| `items` | `impl IntoElement` | 菜单内容，可组合 `fluent_menu_item` 或 `fluent_menu_item_with_icon`。 |

`fluent_toggle_split_button` 在相同参数之外增加：

| 参数 | 类型 | 说明 |
| --- | --- | --- |
| `checked` | `impl Into<Prop<bool>>` | 当前勾选态，由调用方持有。本库不提供非受控勾选或三态。 |
| `on_checked_change` | `impl Fn(bool) + 'static` | 主半被激活时提出下一个值（当前值的反）；调用方把 `checked` 写成新值后才会出现勾选外观。回调在 `press` 之前执行，对应 WinUI 先 `Toggle()` 再 `OnClickPrimary`。 |

`fluent_toggle_split_button_with` 用 `accessibility_label: Prop<Option<SharedString>>` 与 `content: impl IntoElement` 代替 `label`，用来放图标等自定义内容；内容本身隐藏于无障碍树，名称必须由调用方给出或由内容语义提供。

### 落地方式

两半是普通可按下视图而不是 NSH Button：`ButtonElement` 无法退出 Tab 顺序，而 SplitButton 必须只有一个停靠点；视图还能让两半各自持有填充层和半边描边。每半都是「绝对定位填充层 + 内容」，填充层负责静止、悬停、按下、禁用与展开强制按下五种底色，83 ms 过渡只作用于它；描边按上／下／外侧分配到两半，画在不透明填充之上，所以按下时换色不需要重排。

[分裂触发器](../../src/controls/split_button.rs)的外层视图负责角色、名称、展开状态、禁用、焦点环与键盘。[共享锚定弹层](../../src/controls/menu.rs)把定位交给与真实触发器平级的透明视图，不用 `ContextMenu` 包住触发器。这样，NSH 的上下文菜单长按监听不会取消真实触发器子视图的按压，关闭时则通过独立的焦点引用返回控件。

Chevron 由 `ChevronMotion` 驱动：次半按下时下移，松开时回弹；悬停只换色。未复刻 WinUI 的 `SecondaryButtonSpan`：键盘按住时两半同时换底色但不重排，触屏则维持两半独立的命中区和按下样式。

| 项 | 本库取值 | 与上游 |
| --- | --- | --- |
| 高度 | 32 DIP | 一致 |
| 次半宽 | 35 DIP（含右侧 1 DIP 描边） | 一致 |
| 中间分隔线 | 1.5 DIP，与填充同高，颜色沿用 `CONTROL_EDGE` | 上游宽 1 DIP；本库加宽 0.5 DIP |
| 主半内边距 | 左 11 DIP、右 12.5 DIP（右沿内嵌 1.5 DIP 分隔线），文字垂直居中 | 模板为 11／6／11／7，本库用居中近似上下 6／7；右侧多出的 1.5 DIP 保持原分隔线占位 |
| 圆角 | 外层裁剪 4 DIP，两半各留外侧角 | 一致 |
| 填充过渡 | 83 ms 线性，减少动效即时切换 | 一致 |
| 菜单 | 与 DropDownButton 相同的锚定弹层 | 一致 |
| Chevron | 12 DIP 盒、右侧 12 DIP、次级前景、悬停提亮 | 轮廓与尺寸一致；悬停变色是本库选择 |
| 触屏／键盘跨列 | 未实现 | `SecondaryButtonSpan` 未复刻 |
| 命令 | `press` 回调 + 外部 `disabled` | 无 `Command`／`CanExecute`，也不做半禁用 |
| 变体 | 默认样式、`ToggleSplitButton`（`fluent_toggle_split_button` 与 `…_with`） | 无 CommandBar 样式；勾选为布尔受控，不做三态 |

## 验证

独立案例：`cargo run -p fluent-nsh-showcase --bin split_button -- --light`（追加 `--dark` 或 `--high-contrast-preview`）。案例左侧是 SplitButton，右侧一行句子；主半把当前颜色应用到句子，菜单换颜色，下方计数与「Selected／Applied」文字用于观察主半是否真的执行。另有禁用副本和 `Dark theme` 开关，开关原地切换配色，不重置状态。

[Windows 探针](../../scripts/windows/smoke_split_button.py)启动该案例，覆盖浅色、深色与高对比度预览，断言：

1. 关闭态：32 DIP 高、次半 35 DIP、在右侧列旁可见分隔线、报告 `Collapsed`；禁用副本报 `enabled=false`，点击不计数，Tab 跳过。
2. 两半：悬停主半只点亮主半，悬停次半只点亮次半；按住次半时主半保持静止色，松开后菜单展开且两半同时进入按下色。
3. 主半：点击后计数加一、菜单保持关闭；UIA Invoke 同样只执行主操作，Expand／Collapse 只开关菜单。
4. 菜单：8 行、左沿对齐、首行距触发器约 9 DIP（4 DIP 偏移加 5 DIP 行内缩）、行高约 27 DIP；浅色下选 Orange 后，标签与「Applied」更新，句子中的文字实际渲染为 `(202, 80, 16)`，菜单关闭。
5. 键盘：分别检查 Enter 和 Space 按住、重复、松开的计数与焦点丢失后的取消；F4 与 Alt+Down 打开并报 `Expanded`，Escape 关闭并回焦。
6. 视觉复验：浅色静止 251、悬停 246、按下 245；深色检查页面底色与选色后的句子颜色，高对比度预览检查描边。
7. 可选 `--touch`：用 Windows 触摸注入在两半分别长按 750 ms。按住时仅当前半边变色且不触发；松手时只执行该半边的动作，菜单关闭后两半回到静止状态。

定向破坏：把控件高度从 32 改成 36，探针在第一条断言失败，报 `the control is 36.0 DIP tall`；删掉 wrapper 上的 `.disabled(disabled)`，探针报 `the disabled split button reports enabled`。两条都已实测。

环境为 Windows x64 10.0.26200、150% DPI、NSH 0.7.2、rustc 1.98.0。证据在 `target/windows-split-button/`：[浅色](../../target/windows-split-button/light.png)、[菜单展开](../../target/windows-split-button/menu.png)、[深色](../../target/windows-split-button/dark.png)、[高对比度预览](../../target/windows-split-button/contrast.png)。未复验 macOS、其它 DPI、真实系统高对比度主题和减少动效开关；未构建工程 Gallery。

### ToggleSplitButton 案例

独立案例：`cargo run -p fluent-nsh-showcase --bin toggle_split_button -- --light`（追加 `--dark` 或 `--high-contrast-preview`）。它按 WinUI Gallery 的 ToggleSplitButton 页演示列表操作：32 DIP 的图标按钮，主半是列表图标，Flyout 里有「Bulleted list」与「Roman numerals list」。NSH 的编辑框是纯文本，因此示例用独立的预览呈现列表格式，不向原文写入或移除前缀；主半开关预览，菜单切换项目符号或罗马数字，状态行显示勾选与主半点击次数，末尾是 `Dark theme` 开关。

[Windows 探针](../../scripts/windows/smoke_toggle_split_button.py)覆盖浅色、深色与高对比度预览，断言：

1. 布局：整体 32 DIP 高、主半按内容宽、次半 35 DIP；勾选后主半填充为强调色，次半同为强调色，分隔线为强调色上的 21.6% 黑（浅色约 `(0, 81, 151)`、深色约 `(60, 152, 200)`），不是页面灰。
2. 勾选外观：未勾选静止 251、强调色静止 `(0, 103, 192)`、悬停 `(24, 117, 197)`、按下 `(49, 131, 202)`；勾选按下保留强调描边，菜单展开时描边透明。
3. 指针：点主半一次切到 Off 且说明文字变为「unchecked, no list.」，再点一次回到 On；点次半只展开菜单，不改变勾选。
4. 菜单：两行；选「Roman numerals list」后切换预览格式与状态说明，焦点回到按钮；关闭／开启格式与更换列表样式均保留原文（含 `mix. `、`• ` 和末尾换行）。
5. 键盘：Space／Enter 按住不切换、松键切换一次，重复键不切换；F4 打开菜单且不切换勾选；Escape 关闭并回焦。共享键盘路径也由普通 SplitButton 探针验证 Ctrl+F4／Shift+F4 不展开。
6. 无障碍：UIA 节点为 Button，`ToggleState` 跟随勾选，提供 ExpandCollapse 与 Toggle；Toggle 不调用 `press`，`InvokePattern` 不可用，与 WinUI 的 ToggleSplitButton peer 一致。
7. 深色与高对比度预览：深色强调色为 `(76, 194, 255)`；高对比度下，悬停任一半、或按住 Space 时图标仍清晰可见。
8. 动画：取消勾选时采样同一帧的主填充与分隔线；主填充仍偏蓝时，分隔线不得提前变浅。

环境同上。证据在 `target/windows-toggle-split-button/`：[浅色已应用罗马数字](../../target/windows-toggle-split-button/applied.png)、[菜单展开](../../target/windows-toggle-split-button/open.png)、[深色](../../target/windows-toggle-split-button/dark.png)、[高对比度预览](../../target/windows-toggle-split-button/contrast.png)。未复验真实系统高对比度主题、减少动效、触摸长按与其它 DPI；Gallery 的 Flyout 是两个并排按钮，本库复用共享锚定菜单，因此菜单内容呈现为两行菜单项。

## 相关

- [Button](button.md)：同一套填充、边框、焦点环与 83 ms 过渡。
- [DropDownButton](drop-down-button.md)：同一个锚定菜单与箭头动效。
- [样式基准](../winui-style-guide.md)：令牌表与动效约定。
- [Windows 验证记录](../validation-windows.md)：探针方法与先例。
