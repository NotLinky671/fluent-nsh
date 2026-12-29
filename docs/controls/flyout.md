# Flyout

[Learn](https://learn.microsoft.com/windows/apps/design/controls/dialogs-and-flyouts/flyouts) · [WinUI FlyoutBase 源码](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/dxaml/lib/FlyoutBase_partial.cpp) · [FlyoutPresenter 模板](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/CommonStyles/FlyoutPresenter_themeresources.xaml) · [PopupThemeTransition](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/dxaml/lib/PopupThemeTransition_partial.cpp)

`fluent_flyout` 是 WinUI `Flyout`：把任意内容放进 `FlyoutPresenter`，锚定在触发按钮周围，默认 `Top`，支持 13 种 `FlyoutPlacementMode`。点击触发按钮、按 `Space`/`Enter` 切换开合；打开后点击外部、按 `Escape` 或系统返回关闭；焦点在打开时移到内容通过 `FlyoutHandle::focus_on_open` 注册的控件，关闭后返回触发按钮。开合使用官方 `PopupThemeTransition`（位移 + 延迟淡入，关闭保持位移并淡出），支持中断、减少动效与禁用动画。

源码在 [`src/controls/flyout.rs`](../../src/controls/flyout.rs)，单测在 [`src/controls/flyout/tests.rs`](../../src/controls/flyout/tests.rs)，独立样张在 [`showcase/src/bin/flyout.rs`](../../showcase/src/bin/flyout.rs)，原生探针在 [`scripts/windows/smoke_flyout.py`](../../scripts/windows/smoke_flyout.py) 与[反例测试](../../scripts/windows/test_smoke_flyout.py)。实测记录见 [Windows 验证记录](../validation-windows.md)。

## 入口与参数

### `fluent_flyout`

```rust
fluent_flyout(
    trigger: nsh_base::ButtonElement,
    content: impl Fn(FlyoutHandle) -> C + 'static,
    settings: FlyoutSettings,
) -> impl IntoElement
where
    C: IntoElement + 'static,
```

### `fluent_flyout_with_open`

```rust
fluent_flyout_with_open(
    trigger: nsh_base::ButtonElement,
    content: impl Fn(FlyoutHandle) -> C + 'static,
    settings: FlyoutSettings,
    open: impl Into<Prop<Option<bool>>>,
    default_open: bool,
    on_open_change: impl Fn(bool) + 'static,
) -> impl IntoElement
where
    C: IntoElement + 'static,
```

`trigger` 是 `fluent_button` 生成的 `ButtonElement`；组件会在其上附加 `element_ref`、`has_popup(true)`、`expanded(is_open)` 与切换开合的按压监听。`content` 每次挂载时用 `FlyoutHandle` 构建内容。`open` 是受控开合值；`None` 时组件在本地应用请求，`Some(open)` 以调用方为准。`default_open` 只初始化非受控状态，`on_open_change` 在拟改变开合时先收到请求；重复请求（目标值与当前相同）不回调。非受控入口等价于 `open = None`、`default_open = false`、空 `on_open_change`。

### `FlyoutSettings`

| 字段 | 类型 / 默认值 | 对应 WinUI 属性与说明 |
| --- | --- | --- |
| `placement` | `Prop<FlyoutPlacementMode>`，`Top` | `FlyoutBase.Placement`。决定主边（上/下/左/右/覆盖窗口）与沿边对齐（居中/起始/末尾）。 |
| `animations_enabled` | `Prop<bool>`，`true` | `FlyoutBase.AreOpenCloseAnimationsEnabled`。设为 `false` 或主题开启减少动效时，打开与关闭都直接落到终态。 |

带链式构造器：`.new()`, `.placement(...)`, `.animations_enabled(...)`。

### `FlyoutPlacementMode`

| 变体 | 主边与对齐 | NSH 锚定放置 |
| --- | --- | --- |
| `Top`（默认） | 上，居中 | `Placement::Top`、`Align::Center` |
| `Bottom` | 下，居中 | `Placement::Bottom`、`Align::Center` |
| `Left` | 左，垂直居中 | `Placement::Left`、`Align::Center` |
| `Right` | 右，垂直居中 | `Placement::Right`、`Align::Center` |
| `Full` | 覆盖窗口内容区，居中 | 非锚定 `overlay().inset_0()`，不创建 `NshPopup` 窗口 |
| `TopEdgeAlignedLeft` / `TopEdgeAlignedRight` | 上，左/右对齐 | `Placement::Top`、`Align::Start` / `Align::End` |
| `BottomEdgeAlignedLeft` / `BottomEdgeAlignedRight` | 下，左/右对齐 | `Placement::Bottom`、`Align::Start` / `Align::End` |
| `LeftEdgeAlignedTop` / `LeftEdgeAlignedBottom` | 左，上/下对齐 | `Placement::Left`、`Align::Start` / `Align::End` |
| `RightEdgeAlignedTop` / `RightEdgeAlignedBottom` | 右，上/下对齐 | `Placement::Right`、`Align::Start` / `Align::End` |

NSH 锚定浮层以工作区安全区和 4 DIP 外边距解析实际主边（近工作区边缘时上下或左右翻转），`on_position` 报告解析后的主边；`PopupThemeTransition` 的滑动方向按实际主边取值。`Full` 的 Presenter 居中填充窗口内容区并受 456 × 758 DIP 最大尺寸限制。

### `FlyoutHandle`

| 方法 | 说明 |
| --- | --- |
| `close()` / `open()` / `toggle()` | 请求关闭、打开或切换；与触发按钮走同一受控/非受控路径与 `on_open_change` 通知。 |
| `is_open()` | 响应式读取当前开合状态，可在内容绑定中使用。 |
| `focus_on_open(&ElementRef)` | 在内容构建时注册打开后要聚焦的控件（通常给内容里的第一个可聚焦按钮或输入控件加 `element_ref`）。同一次打开中第一次调用生效，后续重建不会把焦点拉回。 |

### 回调与状态语义

- 点击触发按钮、`FlyoutHandle::close/open/toggle`、外部按压、`Escape`/系统返回都会发出一次开合请求；目标与当前状态相同时忽略。受控时 `on_open_change` 先收到请求，回调可写回 `Some(next)` 接受或保持原值拒绝；非受控时在回调后写入本地状态。
- 关闭后内容保留到退场结束再卸载；重新打开会重建内容，`focus_on_open` 的注册在每次全新打开开始时清空。退场途中重新打开时内容保持挂载，不重建，并重新把焦点还给本次打开注册的控件。
- 外部按压由覆盖整个窗口的透明轻关闭盾牌接收，不会穿透到下层控件；退场期间盾牌与浮层的 `pointer_events` 为 `None`，允许再次点击触发按钮重新打开。

## 样式与几何

| 项 | 值 | 依据 |
| --- | --- | --- |
| Presenter 背景 | 常规主题 `ACRYLIC_FALLBACK`（浅色 `#F9F9F9`、深色 `#2C2C2C`）；高对比度预览 `p.surface`（预览为黑） | 模板 `FlyoutPresenterBackground = AcrylicInAppFillColorDefaultBrush`；NSH 独立弹窗不能模糊宿主，沿用本库实色回退，见[已知限制](#已知限制与偏差)。 |
| 描边 / 圆角 | 常规 1 DIP `p.flyout_edge()`（浅色 `shade(15/255)`、深色 `shade(51/255)`）；高对比度 2 DIP `p.ink`（预览白）；圆角 8 DIP | 模板 `FlyoutBorderThemeBrush = SurfaceStrokeColorFlyoutBrush`、`FlyoutBorderThemeThickness` 1 / 高对比度 2、`OverlayCornerRadius = 8`。 |
| 内容内边距 | 左 16、上 15、右 16、下 17 DIP | 模板 `FlyoutContentPadding = 16,15,16,17`。 |
| 尺寸范围 | 最小宽 96 / 最大宽 456 DIP；最小高 40 / 最大高 758 DIP | `FlyoutThemeMinWidth` / `FlyoutThemeMaxWidth` / `FlyoutThemeMinHeight` / `FlyoutThemeMaxHeight`。 |
| 内容滚动 | 垂直滚动，最大高度 `758 − 2 × 描边` DIP | 模板在 `Border` 内放 `ScrollViewer`（Auto/Auto，Zoom Disabled），`ContentPresenter` 使用模板 Padding。 |
| 阴影 | 主题阴影深度 32 DIP | 模板 `SystemShadow` 近似，不含系统噪声；见[主题阴影](../../src/theme.rs)。 |
| 锚定间距 / 安全边距 | 与触发按钮间隙 4 DIP；距工作区安全边至少 4 DIP | `FlyoutBase.FlyoutMargin = 4` 与 NSH overlay `offset(4)` / `margin(4)`。 |
| Full 放置 | 覆盖窗口内容区，四边留 4 DIP，居中并受 456 × 758 DIP 上限约束 | 窗口内容区减去 8 DIP 后与 Presenter 最大尺寸取小；用非锚定窗口内 overlay 与透明背板实现。 |

样张默认窗口 900 × 560 DIP、150% DPI 下，默认 `Top` 浮层表面为 533 × 144 px（约 355 × 96 DIP），宽高均在 Presenter 范围内。

## 状态矩阵

触发按钮沿用 `fluent_button` 的外观与 83 ms 填充过渡；Flyout Presenter 自身没有悬停或按下状态。开合与动画状态如下：

| 状态 | 触发按钮 / 内容 | 浮层 | 焦点与命中 |
| --- | --- | --- | --- |
| Closed | 常规按钮状态；`has_popup=true`、`Expanded=Collapsed` | 不挂载 | 焦点在触发按钮或页面其他控件 |
| Open（稳定） | `Expanded=Expanded` | Presenter 实色背景、1 DIP 常规 / 2 DIP 高对比度描边、8 DIP 圆角、32 DIP 阴影 | 焦点在 `focus_on_open` 注册的控件；窗口内其余区域由轻关闭盾牌拦截 |
| Opening | 同上 | 位移从 ±50 DIP 向 0 收敛；透明度前 83 ms 保持 0 后线性升到 1 | 已可交互；点击外部或触发按钮进入 Closing |
| Closing | 同上，`Expanded=Collapsed` | 位移立即保持 0（若打开中被中断则落到 0），透明度线性 83 ms 降到 0；保持挂载到淡出结束 | `pointer_events = None`，可点击触发按钮或外部重新打开；淡出结束后回焦触发按钮 |
| Reduced motion / `animations_enabled(false)` | 同上 | 打开直接到终态（位移 0、透明度 1）；关闭在下一帧前卸载 | 交互不等待动画；运行中切换设置会立即落到当前终态 |
| Dark | 按钮深色状态 | 背景 `#2C2C2C`，描边深色 `shade(51/255)` | 与浅色相同 |
| High contrast 预览 | 按钮高对比度状态 | 背景 `p.surface`（预览黑），2 DIP `p.ink` 边框（预览白） | 与浅色相同 |

## 交互、键盘与辅助技术

- 触发按钮是 NSH 原生按钮：Tab 可聚焦，点击、`Space`、`Enter` 切换开合。UIA 暴露 Button 角色、名称、`has_popup` 与 `Expanded`/`Collapsed`。
- 打开后由内容调用 `handle.focus_on_open(&element_ref)` 指定焦点目标；组件在内容挂载后通过 `after_answer` 聚焦它（探针验证 UIA `focused` 移到确认按钮，`Enter` 可激活）。关闭或外部轻关闭后焦点返回触发按钮。
- `Escape` 与系统返回走 `on_cancel` 请求关闭；外部按压由全窗口透明盾牌与锚定浮层 `on_press_outside` 共同触发关闭。外部按压不会激活下层按钮。
- 内容中的任意可聚焦控件按 NSH 自身键盘规则工作；Flyout 不自带方向键遍历或列表导航。
- 轻关闭盾牌与 Full 背板标记 `accessibility_elements_hidden(true)`、`focusable(false)`，不进入 UIA 树或 Tab 顺序。内容控件原样暴露其 UIA 角色、名称与状态。

## 动效

### PopupThemeTransition

WinUI `Flyout` 默认把 `PopupThemeTransition` 放在弹层根上。主边决定唯一平移轴：`Top` 从 `+50` DIP（下方）向上滑入，`Bottom` 从 `-50` DIP（上方）向下滑入，`Left` 从 `+50` DIP（右侧）向左滑入，`Right` 从 `-50` DIP（左侧）向右滑入；`Full` 没有位移。打开 367 ms、`cubic-bezier(0.1,0.9,0.2,1.0)` 到 0；透明度 0→1 线性 83 ms、延迟 83 ms；关闭保持位移为 0，透明度线性 83 ms 到 0。

| 触发 / 起态 → 终态 | 层与属性、起止值、轴心或裁剪 | 延迟、时长、曲线 / 关键帧 | 中断策略、减少动效终态 | 上游依据、实现差异、观测量 |
| --- | --- | --- | --- | --- |
| 触发按钮激活，关闭 → 打开（锚定放置） | Presenter `translate_x/y`：按实际主边从 `Top +50 Y`、`Bottom −50 Y`、`Left +50 X`、`Right −50 X` 到 0；`opacity` 0 → 1；窗口边界与阴影随 Presenter 一起移动 | 平移 367 ms、`cubic-bezier(0.1,0.9,0.2,1.0)`；透明度线性 83 ms、延迟 83 ms；在 `on_position` 取得实际放置后的主边，于下一动画帧同时启动两条动画 | 打开途中关闭：取消未执行的启动帧、位移落到 0、从实时透明度开始 83 ms 淡出；减少动效或 `animations_enabled(false)` 直接到终态 | 官方 `PopupThemeTransition`：`FromVerticalOffset` / `FromHorizontalOffset` 按主边 ±50，`s_ShowDuration=367`、`s_HideDuration=83`、`s_OpacityDelay=83`；探针 `light` 首次可见延迟 86.4 ms（含 83 ms 保持与窗口/渲染延迟）、首可见顶边 69 → 终态 57（12 px，150% DPI 下可见位移小于 50 DIP，因为大部分平移发生在透明保持期内）、淡入 90.8 ms，位移持续到 259.1 ms；`bottom` 向下 13 px、`right` 向右 13 px、`left` 向左 13 px、`aligned` 10 px，均单调且首帧早于终态。 |
| 触发按钮激活，关闭 → 打开（Full） | 无平移；`opacity` 0 → 1 | 透明度线性 83 ms、延迟 83 ms；在 Presenter `on_layout` 首次取得布局后启动 | 同锚定打开；减少动效直接到透明度 1 | `Full` 主边无偏移，官方过渡只保留延迟淡入；探针 `full` 验证 456 × 552 DIP 居中填充与背板拦截。 |
| 打开 → 关闭（触发按钮 / 外部按压 / Escape / 系统返回 / `handle.close`） | `translate_x/y` 立即保持 0；`opacity` 从当前值线性到 0；Presenter 保持挂载与固定窗口位置 | 透明度线性 83 ms；淡出结束后才卸载 | 进行中的打开动画停止并落到 0；减少动效在 `after_render` 回焦后下一次提交卸载 | 官方隐藏故事板把平移置 0 并淡出 83 ms；探针 `light` 关闭从 249 线性降到 12（样本 `249→230→187→…→48→30→12`）、淡出 85.7 ms、103.8 ms 卸载，淡出段顶边恒为 57 且全程挂载无闪烁。 |
| 打开途中再次点击触发按钮（打开 → 关闭） | 取消打开启动帧/动画，位移立即落到终态 0，透明度从当前值淡出到 0 | 同关闭；不重播打开 | 代号递增使旧启动帧与旧任务失效；关闭完成后 0.45 s 内无重挂载 | 探针 `interrupt_show` 验证连续挂载、终态位置淡出、最后卸载且无残留弹窗；`Requests` 精确增加 2。 |
| 关闭淡出途中再次点击触发按钮（关闭 → 打开） | 保持已挂载内容；`opacity` 从实时值线性回到 1（不重新等待 83 ms 延迟），`translate_x/y` 从实时值（关闭时已为 0）按 367 ms 曲线到 0 | 透明度 83 ms 线性；平移 367 ms 同曲线 | 淡出任务由代号取消，不会在稍后卸载或清空；重新聚焦 `focus_on_open` 注册控件 | 探针 `interrupt_hide` 在样本 25–205 时点击触发按钮：透明度回升到 249（最后帧 159.3 ms）、顶边保持 57、`Expanded` 在 0.30 s 内保持且内容焦点回到确认按钮。 |
| 减少动效或 `animations_enabled(false)` | 打开：位移 0、透明度 1；关闭：保持当前画面后在下一提交卸载 | 0 ms，无过渡帧 | 运行中把设置切到减少动效或禁用动画时，立即停止动画并落到当前开/关终态 | 探针 `reduced-motion` 与 `no-animations`：打开首帧（36.3 / 27.1 ms）即终态位置与表面色 249、无中间透明度；关闭可见帧保持终态，分别在 6.5 / 9.0 ms 卸载（≤250 ms 阈值）。 |
| 触发按钮状态 / 内容控件状态 | 触发按钮填充 83 ms `BrushTransition`；内容控件按其自身规范 | 按钮 83 ms 线性；Flyout Presenter 无状态过渡 | 减少动效时按钮也瞬切 | 复用 `fluent_button`；Flyout 不额外叠加 Presenter 颜色动画。 |

### 实现要点与容差

- 状态与运动信号：`mounted` 决定 `when` 是否挂载内容（不用 `is_open || closing`，避免关闭瞬间先卸载再重挂导致窗口闪烁）；`closing`、`positioned`、`generation`、`was_open` 与 `animated_value` 的 `x`/`y`/`opacity` 共同持有动画。`start_show` 以 `positioned` 防止重复启动，读取 `closing` / `is_open` / 减少动效 / `animations_enabled` 决定直接落终态还是等待下一动画帧启动 `x.timing` / `y.timing` / `opacity.timing_with`；代号守卫丢弃过期启动帧。打开/关闭与设置切换的 `effect` 均更新代号。
- 中断：打开中关闭时 `x.stop()` / `y.stop()` 后立即 `x.set(0)` / `y.set(0)`，`opacity.timing(0, 83 ms, Linear)` 从实时值淡出，淡出结束后才清 `mounted`。关闭中重开走 `was_closing` 分支：不重置 `initial_focus`、不重新延迟淡入，直接 `timing(1, 83 ms)` 与 `timing(0, 367 ms)`，并在 `after_answer` 中重新聚焦内容目标。设置切到减少动效/禁用动画时停止动画并落到对应终态。
- 焦点：`focus_on_open` 写入 `signal_with(None, SignalEquals::Never)`（`Stored` 不触发响应，无法驱动聚焦），内容挂载后由 `effect` 以 `after_answer` 调用 `ElementRef::focus()`；关闭路径通过 `after_render` 调用 `anchor.focus_back(&flyout_ref)` 返回触发按钮。`flyout_ref` 同时作为聚焦回退目标。
- 轻关闭与穿透：锚定分支先挂载 `overlay().inset_0()` 透明盾牌（无障碍隐藏、不可聚焦、`closing` 时 `pointer_events = None`），再挂载锚定浮层；盾牌接收窗口其余区域的按压并请求关闭，避免下层按钮被激活。Full 分支使用窗口内 `overlay().inset_0()`：绝对定位透明背板负责按压关闭，内层 `p(4)` 居中容器 `pointer_events = BoxNone`，Presenter 自身可交互。
- Presenter 的 `min_w/max_w/min_h/max_h`、`rounded(8)`、1/2 DIP 边框、`flyout_edge`、实色背景、`overflow_hidden`、32 DIP 阴影、`bind_translate_x/y`、`bind_opacity` 与内部 `scroll().max_h(758 − 2 × border)` 共同构成外观；Full 时额外 `w_full().h_full().on_layout(start_show(None))`。
- 探针时间以点击前 `perf_counter` 为起点，受窗口创建、采样线程、PrintWindow 与 150% DPI 取整影响，阈值与实测：
  - 打开 `check_show` 要求首个可见帧前至少有一个不可见帧、首次可见延迟 ≥40 ms、首帧位置比终态小/大至少 3 px（按方向）、位置单调且至少 3 个不同值、可见位移持续 ≥80 ms 且末次位置变化距首可见 ≥120 ms、淡入 40–260 ms 且至少 2 个中间透明度、末帧达到表面色、位移持续到淡入完成后至少 20 ms。实测 `light` 延迟 86.4 ms、淡入 90.8 ms；`bottom` 99.2 ms / 78.7 ms；`right` 87.5 ms / 91.4 ms；`left` 96.0 ms / 82.6 ms；`aligned` 112.8 ms / 72.8 ms；`near-top` 89.9 ms / 89.9 ms。淡入样本在采样抖动下会略偏离 83 ms，断言只检查 40–260 ms 范围与至少两个中间值，不宣称与 83 ms 精确相等。
  - 关闭 `check_hide` 要求全程连续挂载无 `None` 间隙、淡出前至少一帧完整表面色、透明度非增、至少一个中间透明度、淡出期间位置变化 ≤1 px、淡出 30–260 ms、淡出开始后 ≤350 ms 卸载。实测 `light` 淡出 85.7 ms、103.8 ms 卸载，淡出段顶边恒为 57。
  - 几何 `check_geometry` 以弹窗 `PrintWindow` 包围盒和 UIA 触发按钮 bounds 计算屏幕坐标，要求宽高在 96–456 / 40–758 DIP 内、间隙 4 DIP ±3 px、居中或指定边对齐 ±3 px（或工作区夹取后仍在窗口/工作区内）。实测 `light` 表面 `[936,448,1469,592]`、触发 `[1135,597,1269,644]`、间隙 5 px；`bottom` 间隙 8 px；`right`/`left` 间隙 6 px；`aligned` 左边与触发按钮左边同为 1135 px；`near-top` 把触发按钮移到工作区顶部（`trigger_target_top = 108`）后翻到下方并向下运动。几何边界包含阴影/抗锯齿取整，故容差为 ±3 px。
  - Full 几何 `check_full_geometry` 在内容区顶部空白行和左侧空白列取连续表面色，实测内区 `[336,7,1013,832]`（678 × 826 px，即外框 456 × 552 DIP），与窗口 1350 × 840 px（900 × 560 DIP）减 8 DIP 边距一致，水平居中、顶部偏移 ±4 px 内，且内容确认按钮左边与 16 DIP 内边距吻合；Full 不创建 `NshPopup` 窗口，点击背板区域的外部按钮只关闭不触发下层。
  - 反例 `test_smoke_flyout.py` 共 20 项，覆盖四个方向的正确/错误方向、错轴、反向位移、跳过中间位置、缺少不可见帧/延迟、跳过淡入、中间透明度不足、平移过短、淡入过慢、平移早停、关闭移动、关闭无淡出、淡出前消失、淡出变亮、淡出中卸载、关闭后未卸载、滞留过久、淡出过慢和空轨迹均会使断言失败。

## 已知限制与偏差

- **背景材质**：Presenter 使用 `ACRYLIC_FALLBACK` 实色近似官方 `AcrylicInAppFillColorDefaultBrush`，没有宿主背景模糊与噪声；高对比度使用 `p.surface`。这是 NSH 独立弹窗不能直接模糊宿主的既有回退方式。
- **焦点自动选择**：WinUI `Flyout` 自动聚焦 Presenter 中第一个可聚焦子元素；本库需要在内容构建时通过 `handle.focus_on_open(&element_ref)` 显式注册目标。未注册时焦点保持在触发按钮，不会自动搜索内容树。
- **放置安全区**：NSH 0.11.1 的锚定浮层按显示器工作区而非窗口客户区计算翻转与 4 DIP 边距；触发按钮靠近窗口边缘且工作区内仍有空间时，浮层可伸出窗口边界。WinUI 窗口化 Flyout 默认受根边界约束，本库无法通过 NSH 覆盖该行为；样张将触发按钮居中以避免默认场景越界，近工作区顶部翻转通过移动样张自身窗口验证。
- **未实现属性**：没有 `FlyoutShowOptions` / `ShowAt` / 动态改 placement target、`LightDismissOverlayMode` 调暗、`ShouldConstrainToRootBounds`、`XamlRoot`、`FlyoutPresenterStyle`、`ContentTransitions` 或 `OverlayInputPassThroughElement`（默认阻止穿透）；`Full` 以窗口内容区实现，不创建独立顶层弹窗。
- **内容键盘导航**：Flyout 不提供菜单式的上下方向键导航；内容控件按各自规范处理键盘。长内容只有垂直滚动，水平滚动与缩放未配置；长文本、窄窗口与多显示器/负坐标/DPI 切换未在探针中覆盖。
- **无障碍**：触发按钮、内容按钮与 `Expanded`/`has_popup` 状态已由 UIA 验证；未验证屏幕阅读器完整朗读、IME、触摸、真实系统高对比度/减少动效开关（仅主题预览与强制标志）。
- **平台**：Windows 原生窗口与探针已验证；macOS 仅按库现有 overlay 抽象编写，未交叉编译或运行。

## 样张

```sh
cargo run --locked -p fluent-nsh-showcase --bin flyout
```

独立样张复刻“清空购物车”确认场景：标题 `Flyout`、触发按钮 `Empty cart`、内容提示 `All items will be removed. Do you want to continue?` 与确认按钮 `Yes, empty my cart`；实时输出 `Cart: N items`、`Requests: N`（开合请求计数）、`Background: N`（下层按钮点击计数）、`Motion: PopupThemeTransition/Instant`，另有 `Background action` 按钮验证轻关闭盾牌不会穿透。可用标志：`--placement=<top|bottom|left|right|full|top-left|top-right|bottom-left|bottom-right|left-top|left-bottom|right-top|right-bottom>`、`--near-top`（把触发按钮放在窗口顶部，配合移动窗口验证翻转）、`--near-right`（把触发按钮推到右侧，验证 `Left` 放置）、`--no-animations`，以及共享主题标志 `--light`/`--dark`/`--high-contrast-preview`/`--reduced-motion`。测试只构建和运行独立样张，不构建、不启动旧 Gallery。

## 验证

- Rust 无窗口单测 `cargo test --locked -p fluent-nsh --lib flyout` 覆盖：默认值（`Top`、动画开启、Presenter 尺寸/内边距/圆角/间隙/边距常量）、13 种放置到 NSH 主边与对齐的映射、各主边入场偏移、`PopupThemeTransition` 采样（367 ms 曲线、83 ms 延迟淡入、83 ms 关闭淡出）、打开/关闭/内容状态与回调计数、`default_open` 与 `handle.close`、初始关闭与 `toggle`、受控拒绝/接受、`animations_enabled(false)` 无淡出卸载、Full 挂载内容。
- Windows 原生探针（不占用鼠标和窗口，全部 `PostMessageW` + UIA + `PrintWindow`；仅 `near-top` 用 `SetWindowPos(... NOSIZE|NOZORDER)` 移动样张自身窗口）：

```sh
python scripts/windows/smoke_flyout.py \
  --exe target/debug/flyout.exe \
  --out target/probe/flyout
```

11 个用例：`light`（打开/关闭轨迹、几何、焦点、外部/背景点击、Escape、Space/Enter、确认、双向中断）、`dark`、`high-contrast-preview`、`reduced-motion`、`no-animations`、`bottom`、`right`、`left`、`aligned`、`near-top`、`full`。轨迹、几何与截图保存在 `target/probe/flyout/<case>/`（本地产物，不入库）。

- 定向反例 `python -m unittest discover -s scripts/windows -p 'test_smoke_flyout.py'` 共 20 项，验证错误方向、错轴、反向位移、缺少延迟/不可见帧、跳过淡入、中间透明度不足、平移过短、淡入过慢、平移早停、关闭移动、关闭无淡出、淡出前消失、淡出变亮、淡出中卸载、关闭后未卸载、滞留过久、淡出过慢和空轨迹都会使断言失败。

实际环境、命令结果、动画时间与未验证项见 [Windows 验证记录](../validation-windows.md)。
