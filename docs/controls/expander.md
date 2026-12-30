# Expander

对应 WinUI 的 `Expander`（`Expander.xaml` / `Expander_themeresources.xaml`，上游固定提交 `144a053c`）。外观与交互来自 `DefaultExpanderStyle` 及 `ExpanderHeaderDownStyle` / `ExpanderHeaderUpStyle`：48 DIP 最小高的标题行、右侧 32 × 32 DIP chevron 按钮和可展开的内容卡片；chevron 使用真正的 `AnimatedChevronUpDownSmallVisualSource` Lottie 时间线与 `AnimatedIcon` 状态机。源码在 [`src/controls/expander.rs`](../../src/controls/expander.rs) 与 [`src/controls/expander/chevron.rs`](../../src/controls/expander/chevron.rs)，独立样张在 [`showcase/src/bin/expander.rs`](../../showcase/src/bin/expander.rs)，回归探针在 [`scripts/windows/smoke_expander.py`](../../scripts/windows/smoke_expander.py)。像素与动效实测见[Windows 验证记录](../validation-windows.md)。

上游依据：
[Expander.xaml](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/Expander/Expander.xaml) ·
[Expander_themeresources.xaml](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/Expander/Expander_themeresources.xaml) ·
[Expander.cpp](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/Expander/Expander.cpp) ·
[ExpanderAutomationPeer.cpp](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/Expander/ExpanderAutomationPeer.cpp) ·
[AnimatedChevronUpDownSmallVisualSource.cpp](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/AnimatedIcon/AnimatedVisuals/AnimatedChevronUpDownSmallVisualSource.cpp) ·
[AI_AnimatedIcon.cpp](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/AnimatedIcon/AI_AnimatedIcon.cpp)

## 入口与参数

### `fluent_expander`

```rust
fluent_expander(
    header: impl Into<Prop<Option<SharedString>>>,
    is_expanded: impl Into<Prop<bool>>,
    settings: ExpanderSettings,
    change: impl Fn(bool) + 'static,
    content: impl IntoElement,
) -> View
```

### `fluent_expander_with_header`

```rust
fluent_expander_with_header(
    accessibility_label: impl Into<Prop<Option<SharedString>>>,
    header: impl IntoElement,
    is_expanded: impl Into<Prop<bool>>,
    settings: ExpanderSettings,
    change: impl Fn(bool) + 'static,
    content: impl IntoElement,
) -> View
```

| 参数 | 类型 | 说明 |
| --- | --- | --- |
| `header` | `impl Into<Prop<Option<SharedString>>>` | 标题文字，同时是根节点的可访问名称。长文本按 `whitespace_normal` 换行，标题行随内容长高，超过 48 DIP 最小高。 |
| `accessibility_label` | `impl Into<Prop<Option<SharedString>>>` | 自定义标题视觉的显式可访问名称；标题视觉本身对辅助技术隐藏。 |
| `is_expanded` | `impl Into<Prop<bool>>` | 展开状态的唯一真相，可传 `bool` 或响应式值。组件只在激活时通过 `change` 提案目标状态，本身不修改调用方状态。 |
| `settings` | `ExpanderSettings` | `expand_direction`（默认 `Down`，`.up()` 选择 `Up`）与 `disabled`（默认 `false`）。方向在构建时读取，决定列顺序、圆角拼接与 chevron 的 On/Off 含义。 |
| `change` | `impl Fn(bool) + 'static` | 激活回调，载荷是提案的展开值。禁用或目标值与当前值相同时不调用。 |
| `content` | `impl IntoElement` | 内容卡片内的任意元素；折叠时保持挂载、隐藏且不占流内高度，因此首次展开前已知高度，折叠期间子控件状态不丢失。 |

返回的原生根节点是 `Button` 角色并暴露 `ExpandCollapse` 模式：`expanded` 状态随 `is_expanded` 更新；可用时提供 `activate`、`expand`、`collapse` 三个动作，禁用时不提供动作且不可聚焦。`activate` 切换状态，`expand` / `collapse` 只提案各自目标并忽略空操作，与 WinUI `ExpanderAutomationPeer`（`ControlType.Button` + `IExpandCollapseProvider`）一致。指针和键盘只在按下后松开时提交，按下后移出或失焦则取消；Space / Enter 在抬起时激活，且仅在根节点（标题自身）持有焦点时生效，内容区子控件（包括嵌套 Expander）获得焦点时的键盘事件沿祖先冒泡到外层时会被忽略。`ExpandDirection::Up` 把内容放在标题上方，展开时标题按布局立即移到内容下方，内容从下方滑入。

## 样式默认值

| 项 | 值 | 依据 |
| --- | --- | --- |
| 最小宽 / 高 | 宽 96 DIP（`FlyoutThemeMinWidth`），标题与内容各最小高 48 DIP | 模板 `MinWidth`、`ExpanderMinHeight`。 |
| 圆角 | 4 DIP（`ControlCornerRadius`） | 模板。折叠标题四角圆角；展开后标题与内容相接的一侧变直角，另一侧保持圆角（Down：标题底角直、内容顶角直；Up：内容底角直、标题顶角直）。 |
| 标题内边距 | 左 16 / 上 0 / 右 0 / 下 0 DIP | `ExpanderHeaderPadding="16,0,0,0"`。 |
| 标题字号 | 14 / 20 DIP，常规字重 | 模板继承正文样式。 |
| Chevron 盒 | 32 × 32 DIP，圆角 4，左 20 / 右 8 DIP，垂直居中 | `ExpanderChevronButtonSize`、`ExpanderChevronMargin="20,0,8,0"`。 |
| Chevron 字形 | 12 × 12 DIP，居中绘制 | `ExpanderChevronGlyphSize`；方向由旋转 0° / 180° 表达。 |
| 内容内边距 | 四边 16 DIP | `ExpanderContentPadding="16"`。 |
| 描边 | 标题 1 DIP（高对比度 2 DIP）；chevron 盒 0 DIP（高对比度 2 DIP）；内容卡片四边 1 DIP（高对比度仍 1 DIP） | `ExpanderHeaderBorderThickness`、`ExpanderChevronBorderThickness` 仅在高对比度覆盖为 2；内容使用默认 `BorderThickness="1"`，高对比度不覆盖。 |
| 内容边框方向 | Down：左 / 右 / 下；Up：上 / 左 / 右 | `ExpanderContentDownBorderThickness="1,0,1,1"`、`ExpanderContentUpBorderThickness="1,1,1,0"`。 |

普通主题按页面底色合成：浅色页面 `#F3F3F3`、深色页面 `#202020`、缩放 1.5 的 1350 × 1350 客户区。标题填充 `CardBackgroundFillColorDefault` 为 `#B3FFFFFF`（浅色合成 251）/ `#0DFFFFFF`（深色 43）；标题描边 `CardStrokeColorDefault` 为浅色 236 / 深色 39；内容填充 `CardBackgroundFillColorSecondary` 为 `#80F6F6F6`（浅色 244）/ `#08FFFFFF`（深色 39）；内容描边浅色 230 / 35。高对比度预览使用 `Palette` 静态映射：页面与内容黑底，标题 / chevron / 内容描边窗口文字色（白），强调与悬停、按下用 `Highlight`（样张中黄色 `255, 255, 0`）。

## 状态矩阵

| 状态 | 标题前景 | 标题描边 | Chevron 盒填充 / 描边 | Chevron 状态 |
| --- | --- | --- | --- | --- |
| 普通 | `TextFillColorPrimary`（浅 26 / 深 255 / 高对比度白） | 浅 236 / 深 39 / 高对比度白 | 透明 / 透明 | `NormalOff` 或 `NormalOn`（按方向和展开值） |
| 悬停 | 同普通 | 同普通 | 透明 / 透明（高对比度：透明 / `Highlight`，前景 `Highlight`） | `PointerOverOff` / `PointerOverOn` |
| 按下（指针或 Space / Enter 未抬起） | 同普通 | 同普通（高对比度：`Highlight`） | 普通主题：`SubtleFillColorSecondary`（浅合成 242、深 56）→按下 `SubtleFillColorTertiary`（浅 245、深 51）；高对比度透明底 + `Highlight` 描边与字形 | `PressedOff` / `PressedOn` |
| 禁用 | `TextFillColorDisabled`（浅 97 / 深 153 / 高对比度灰） | 普通主题同普通描边；高对比度灰 | 透明 / 透明（高对比度：`ButtonFace` 填充 / 灰描边） | 映射到 `NormalOff` / `NormalOn`，切到规范姿态 |

状态填色与尺寸的切换是瞬时的，没有 `BrushTransition`；只有 chevron 通过 `AnimatedIcon` 状态机播放标记过渡。禁用优先于悬停与按下；禁用时指针、键盘、触摸与 UIA 动作都被忽略，且不进入焦点顺序。鼠标或键盘可见焦点沿用共享 Fluent 焦点环（2 DIP 外描边、2 DIP 偏移，高对比度用焦点色），仅在键盘 / 程序化焦点可见模式下出现。

## 动画

“Down / Up” 指 `ExpandDirection`；“展开 / 收起”指内容相对标题的滑入方向。上游 VisualState 名按终态命名：Down 展开是 `ExpandDown`、收起是 `CollapseUp`；Up 展开是 `ExpandUp`、收起是 `CollapseDown`。本库把每条故事板换成 NSH 关键帧：内容 `translate_y` 使用实测内容高度，chevron 逐条实现 Lottie 标记的旋转与偏移通道，颜色、圆角、可见性保持上游的瞬时切换（收起结束点除外）。

| 触发 / 起态 → 终态 | 层与属性、起止值、轴心或裁剪 | 延迟、时长、曲线 / 关键帧 | 中断策略、减少动效终态 | 上游依据、实现差异、观测量 |
| --- | --- | --- | --- | --- |
| Down 展开 | 内容卡片整体 `translate_y`：`-contentHeight` → 0；外层裁剪视口；可见性在 0 ms 变可见 | 0 延迟；333 ms；`cubic-bezier(0.0, 0.0, 0.0, 1.0)` | 反向收起立即停止旧播放并清掉旧完成回调；减少动效直接显示在 0 | `ExpandDown`：`DiscreteDoubleKeyFrame(0)` + `SplineDoubleKeyFrame 0.333`。本库首帧先把位移设为 `-height` 再启动关键帧，避免首帧闪到终点。探测卡底边相对 16 DIP 内边距的亚像素重心，拟合曲线偏差 RMS ≤ 0.07。 |
| Down 收起 | 内容 `translate_y`：0 → `-contentHeight`；到终点后隐藏并从流内移除 | 0 延迟；位移 167 ms；`cubic-bezier(1.0, 1.0, 0.0, 1.0)`；0.167 s 时 `Visibility=Collapsed` | 收起被打断时旧任务不能隐藏新展开内容（代次检查）；减少动效立即隐藏 | `CollapseUp`：位移 0.167 s，`Visibility` 关键帧 0.167 s。观测隐藏时间减去拟合输入偏移 ≈ 167 ms。 |
| Up 展开 | 内容行进入布局把标题立即移到展开位置；内容 `translate_y`：`+contentHeight` → 0；裁剪视口 | 0 延迟；333 ms；`cubic-bezier(0.0, 0.0, 0.0, 1.0)` | 同上；减少动效内容直接在 0 且标题直接到展开位置 | `ExpandUp`：`DiscreteDoubleKeyFrame` + 0.333 s。观测卡片顶边向上移动的进度。 |
| Up 收起 | 内容 `translate_y`：0 → `+contentHeight`；在终点保持后隐藏并收回标题位置 | 0 延迟；位移 167 ms；`cubic-bezier(1.0, 1.0, 0.0, 1.0)`；隐藏关键帧在 200 ms（33 ms 停顿） | 同上；减少动效立即隐藏 | `CollapseDown`：位移 0.167 s、`Visibility` 0.2 s。观测隐藏时间减去输入偏移 ≈ 200 ms。 |
| 展开方向反转 / 快速连续切换 | 同一内容 `translate_y` 与 chevron 三通道 | 新动画从当前布局高度重新开始，替换旧动画 | 收起代次不匹配则忽略隐藏；chevron 的 `QueueOne` 排队最多 4 个状态，满时立即启动最旧一项，旧完成回调按 id 忽略 | 上游 `AnimatedIcon` 队列规则（`AI_AnimatedIcon.cpp`）。Rust 单测覆盖队列与旧代次。 |
| Chevron 普通 vs 悬停 / 按下 | 旋转（度，轴心为 12 DIP 图标中心）与 `offset_x` / `offset_y`（DIP，从规范 `(24, 24)` Lottie 点换算，48 空间 × 0.25） | 普通 ↔ 悬停、悬停 ↔ 按下、按下 ↔ 普通等 18 个标记；普通 `NormalOff→NormalOn` 483.3 ms、`NormalOn→NormalOff` 484.2 ms，指针 / 按下类标记 150 ms；60 fps、260 帧 Lottie 时间线；旋转 0° / 180°，带偏移回弹（普通标记约 200 ms 处先有小偏移，约 250 ms 旋转翻转，末段归位） | 标记截断 Bézier 时重新归一化子曲线；无对应标记则切到第一个以此状态结尾的标记末帧；减少动效直接切到标记终态或规范姿态 | `AnimatedChevronUpDownSmallVisualSource` 与 `AI_AnimatedIcon.cpp`。Up 方向把 Off/On 语义交换：折叠是 `On`，展开是 `Off`。探针按前景掩码连续测首次变化与稳定时刻。 |
| 悬停 / 按下 / 禁用配色与圆角 | 标题、chevron 盒、边框、圆角 | 即时切换 | 无动画 | 模板状态 `Storyboard` 全部使用 `KeyTime="0"` 的离散对象动画。 |

减少动效时：内容展开直接可见并位于 0，收起直接隐藏并收回布局，chevron 取消队列并切到该状态结束姿态；交互与回调时机不依赖动画结束。探针的 `reduced-motion` 用例在 320 ms 窗口内逐帧确认内容没有中间行、chevron 保持规范姿态并最终稳定。

## 已知偏差

- 焦点视觉使用 NSH 共用焦点环，不逐像素复制 WinUI 系统焦点的横纵边距；根节点是可聚焦的 `Button` / `ExpandCollapse` 节点，内部标题与 chevron 对辅助技术隐藏，不同于 WinUI 的 `Expander` + 内部 `ToggleButton` 子树。
- 内容卡片在折叠时仍挂载但绝对定位隐藏，以保留子树状态；WinUI 模板通过 `Visibility=Collapsed` 也保留内容对象，但不保证 NSH 与 XAML 在布局缓存上的逐项等价。
- 内容滑入只绑定 `translate_y`，外层视口的裁剪由 `overflow_hidden` 承担；WinUI 模板在代码中另有 Composition Clip，本库没有复制该裁剪器的实现细节。
- 内容卡片的描边厚度沿用模板默认 1 DIP（高对比度也是 1 DIP），与标题 / chevron 的高对比度 2 DIP 不同；已按官方资源逐项核对。
- 悬停与按下状态的 chevron 标记过渡在 Rust 单测中覆盖关键帧与时序；原生探针逐帧测量聚焦于展开和收起时的普通标记，未对每个悬停 / 按下标记做连续帧采样。
- 未在真实 WinUI 3 窗口对照同一操作录像；上游参数取自固定提交的模板、代码与生成的可视化源。高对比度使用静态预览配色，未读取实时系统主题颜色。

## 验证

[独立 Expander 探针](../../scripts/windows/smoke_expander.py)覆盖五个用例：

- `light`：六个样张加嵌套样例的 UI Automation 树（Button 角色、名称、`ExpandCollapse` 展开状态、禁用态、可聚焦性）、几何与圆角（标题 / 内容 / chevron 盒 / 字形）、长标题换行和高度、Theme 令牌像素、按下态 chevron 底色与高对比度边框、UIA `expand` / `collapse` 空操作与 `invoke` 切换、Space / Enter 抬起提交与模糊取消、嵌套 Expander 获得焦点时 Space / Enter 只切换内层而外层保持状态、冲突中断、旧收起完成不能隐藏重展开内容、禁用时像素零变化和动作无效、自定义标题视觉与可访问名称、初始展开像素。
- `dark` 与 `high-contrast-preview`：主题配色与展开 / 收起完整轨迹、chevron 标记时间、最终折叠截图。
- `reduced-motion`：减少动效下内容与 chevron 直接到终态，仍可交互。
- `up`：向上布局、圆角与描边方向、展开与收起轨迹、标题位置与隐藏停顿（约 200 ms 的逻辑时长）。

探针在 Windows 上通过隐藏桌面运行（`scripts/windows/hidden_desktop.py`）并使用 `--headless`，所有输入均为 `PostMessageW`，采帧为 `PrintWindow`，不移动真实鼠标、不改变交互桌面前台窗口；运行日志和截图落在 `target/expander-smoke/<case>/`。流程与最终结果见[Windows 验证记录](../validation-windows.md)。

## 用法

```rust
let details_open = signal(false);
fluent_expander(
    "高级设置",
    details_open,
    ExpanderSettings::new(),
    move |next| details_open.set(next),
    view().flex_col().gap(px(8.0)).child(text("内容是普通元素，折叠时保持挂载。")),
);

// 向上展开并初始打开
let open_up = signal(true);
fluent_expander(
    "通知",
    open_up,
    ExpanderSettings::new().up(),
    move |next| open_up.set(next),
    text("初始展开时首帧就在最终位置。"),
);

// 自定义标题：由根节点提供可访问名称
let custom_open = signal(false);
fluent_expander_with_header(
    "自定义标题",
    view().flex_row().gap(px(8.0)).child(text("自定义视觉")),
    custom_open,
    ExpanderSettings::new().disabled(false),
    move |next| custom_open.set(next),
    text("内容"),
);
```
