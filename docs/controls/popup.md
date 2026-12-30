# Popup

[Learn](https://learn.microsoft.com/windows/apps/develop/ui/controls/dialogs-and-flyouts/popup) · [Gallery](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/Popup/PopupPage.xaml) · [Popup 实现](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/dxaml/lib/Popup_Partial.cpp) · [CPopup](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/components/elements/Popup.cpp) · [PopupThemeTransition](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/dxaml/lib/PopupThemeTransition_Partial.h) · [ThemeAnimations](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/dxaml/lib/ThemeAnimations.cpp)

`fluent_popup` 是 WinUI `Popup` 的受控实现：单个 `child` 叠在窗口内容之上，自身不占布局空间，也没有默认模板与默认过渡；调用方提供内容、外观与开合状态。放置按 WinUI 的 `SetPositionFromPlacement` 计算目标对齐与越界翻转，轻关闭层、`PopupThemeTransition` 与减少动效遵循 `CPopup` 和官方故事板。

源码在 [`src/controls/popup.rs`](../../src/controls/popup.rs)，单测在 [`src/controls/popup/tests.rs`](../../src/controls/popup/tests.rs)，独立样张在 [`showcase/src/bin/popup.rs`](../../showcase/src/bin/popup.rs)，原生探针在 [`scripts/windows/smoke_popup.py`](../../scripts/windows/smoke_popup.py) 与[反例测试](../../scripts/windows/test_smoke_popup.py)。实测记录见 [Windows 验证记录](../validation-windows.md)。

## 入口与参数

### `fluent_popup`

```rust
fluent_popup(
    open: impl Into<Prop<bool>>,
    settings: PopupSettings,
    on_open_change: impl Fn(bool) + 'static,
    child: impl Fn() -> AnyElement + 'static,
) -> impl IntoElement
```

### `fluent_popup_with_open`

```rust
fluent_popup_with_open(
    open: impl Into<Prop<Option<bool>>>,
    default_open: bool,
    on_open_change: impl Fn(bool) + 'static,
    settings: PopupSettings,
    child: impl Fn() -> AnyElement + 'static,
) -> impl IntoElement
```

`open` 是受控开合值；`None` 时组件在本地应用请求，`Some(open)` 以调用方为准。`default_open` 只初始化非受控开合状态，`on_open_change` 在拟改变开合时收到请求。非受控入口等价于 `open = None`、`default_open = false`、空 `on_open_change`。`fluent_popup` 等价于受控 `Some(open)`。

### `fluent_popup_with_events`

```rust
fluent_popup_with_events(
    open: impl Into<Prop<Option<bool>>>,
    default_open: bool,
    on_open_change: impl Fn(bool) + 'static,
    settings: PopupSettings,
    events: PopupEvents,
    child: impl Fn() -> AnyElement + 'static,
) -> impl IntoElement
```

`child` 只在打开期间构建；关闭后即卸载，需要在多次打开间保留的状态应放在调用方的信号中。`PopupEvents` 提供 `.opened(Fn())`、`.closed(Fn())`、`.actual_placement_changed(Fn(PopupPlacementMode))`：`opened` 在打开时（包括初始即打开）触发；`closed` 在关闭开始、退场过渡启动时触发；`actual_placement_changed` 只在打开且未关闭、实际放置与上次不同时触发，`Auto` 下保持 `Auto`。

### `PopupSettings`

| 字段 | 类型 / 默认值 | 对应 WinUI 属性与说明 |
| --- | --- | --- |
| `placement_target` | `Prop<Option<ElementRef>>`，`None` | `PlacementTarget`。`desired_placement` 非 `Auto` 时作为放置基准，打开前必须已挂载；目标移动或尺寸变化会实时重新放置。 |
| `desired_placement` | `Prop<PopupPlacementMode>`，`Auto` | `DesiredPlacement`。见下方放置规则。 |
| `horizontal_offset` | `Prop<f32>`，`0` | `HorizontalOffset`。加在放置结果或声明位置上，不参与越界翻转。 |
| `vertical_offset` | `Prop<f32>`，`0` | `VerticalOffset`。同上。 |
| `light_dismiss` | `Prop<bool>`，`false` | `IsLightDismissEnabled`。打开时消费外部按压、Escape 关闭、焦点移入弹层并在关闭时返回；关闭时外部按压与 Escape 交给窗口。 |
| `light_dismiss_overlay` | `Prop<LightDismissOverlayMode>`，`Auto` | `LightDismissOverlayMode`。见下方遮罩规则。 |
| `transition` | `Prop<Option<PopupThemeTransition>>`，`None` | `ChildTransitions` 的 `PopupThemeTransition`。默认 `None`（WinUI `Popup` 没有默认子过渡），即瞬开瞬关。 |
| `focus_return` | `Prop<Option<ElementRef>>`，`None` | NSH 扩展：轻关闭弹层关闭时焦点返回的元素；`None` 回退到 `placement_target`。WinUI 恢复打开前的焦点元素，NSH 无法查询该元素。 |

带链式构造器：`.placement_target(...)`, `.desired_placement(...)`, `.horizontal_offset(...)`, `.vertical_offset(...)`, `.offsets(h, v)`, `.light_dismiss(...)`, `.light_dismiss_overlay(...)`, `.transition(...)`, `.focus_return(...)`。

### `PopupThemeTransition`

| 字段 | 类型 / 默认值 | 对应 WinUI 属性 |
| --- | --- | --- |
| `from_horizontal_offset` | `Prop<f32>`，`0` | `FromHorizontalOffset`，入场起始水平位移（DIP）。 |
| `from_vertical_offset` | `Prop<f32>`，`0` | `FromVerticalOffset`，入场起始垂直位移（DIP）。 |

构造：`PopupThemeTransition::new()` 或 `.from_horizontal_offset(...)`、`.from_vertical_offset(...)`。偏移在打开时读取，可以跟随 props。

### `PopupPlacementMode`

`Auto`（默认）、`Top`、`Bottom`、`Left`、`Right`、`TopEdgeAlignedLeft`、`TopEdgeAlignedRight`、`BottomEdgeAlignedLeft`、`BottomEdgeAlignedRight`、`LeftEdgeAlignedTop`、`LeftEdgeAlignedBottom`、`RightEdgeAlignedTop`、`RightEdgeAlignedBottom`。

- `Left` / `Right` 跟随书写方向：RTL 下物理镜像，与 WinUI `GetMajorPlacementFromPlacement` 一致；`Top` / `Bottom` 不镜像。
- 居中模式（`Top` / `Bottom` / `Left` / `Right`）在交叉轴上居中；EdgeAligned 模式把弹层边缘对齐目标同侧边缘（`*EdgeAlignedLeft/Right` 在 RTL 下镜像为物理右/左对齐）。

### 放置规则

按 WinUI `SetPositionFromPlacement` 与 `ArrangeOverride`：

1. `desired_placement == Auto`、没有已挂载的 `placement_target`，或子内容宽/高为 0 时不计算放置：弹层位于自身声明位置（`left` / `top`）加偏移，`ActualPlacement` 等于 `DesiredPlacement`。
2. 否则以目标在根窗口中的矩形为基准，按主轴（`MajorSide`）与交叉轴（`Justification`）计算基础位置。
3. 越界时翻转，最多两轮：右侧溢出则主轴 `Right → Left`、左对齐 `Left → Right`；左侧溢出则主轴 `Left → Right`、右对齐 `Right → Left`；顶部溢出则主轴 `Top → Bottom`、底部对齐 `Bottom → Top`；底部溢出则主轴 `Bottom → Top`、顶部对齐 `Top → Bottom`。每轮翻转后用新的主轴/对齐重新计算位置，再次越界再翻一轮。
4. `ActualPlacement` 由最终主轴与对齐反推；`HorizontalOffset` / `VerticalOffset` 在翻转完成后才加入，与 WinUI 在 arrange 阶段加偏移一致。
5. `ActualPlacementChanged` 在打开且未关闭、结果变化时触发；`Auto` 下保持 `Auto`。

### 遮罩与轻关闭

- `LightDismissOverlayMode::Auto`：桌面与 `Off` 相同（不遮暗）；官方只在 Xbox 上默认显示。
- `LightDismissOverlayMode::On`：`light_dismiss` 为真且打开时在窗口上铺 `#4D000000`（`SmokeFillColorDefault`，约 30% 黑），浅色/深色相同；高对比度取主题 `surface`（系统窗口底色）。`light_dismiss` 为假时不显示。
- 遮罩只在 `mounted && light_dismiss && !closing` 时挂载；关闭一开始就移除遮罩（与 `CPopup::Close` 移除轻关闭层一致），不随子内容淡出。打开时遮罩与子内容共用同一 `PopupThemeTransition` 时间线、位移为 0。
- 轻关闭层覆盖整个窗口并消费按压：点击弹层外会请求 `on_open_change(false)`，不会穿透到下层控件（探针确认外部滑块值不变）。按压弹层内容本身不关闭。`Escape` 经 `on_cancel` 请求关闭。没有 `light_dismiss` 时不挂轻关闭层、不注册 `on_cancel`，外部按压直接作用于窗口内容，弹层跟随偏移变化。

## 样式与几何

`Popup` 没有默认模板，库不绘制弹层外观、边框、圆角或阴影；`child` 由调用方提供。独立样张复刻 Gallery `PopupPage.xaml` 的示例卡片：

| 项 | 值 | 依据 |
| --- | --- | --- |
| 卡片 | 最小宽 240 DIP，内边距 16 DIP，列间距 8 DIP，圆角 8 DIP，1 DIP 描边 | Gallery `PopupPage.xaml` 的 `MinWidth=240`、`Padding=16`、`Spacing=8`、`OverlayCornerRadius`、`BorderThickness=1`。 |
| 卡片背景与描边 | `p.surface` 实色、`p.surface_stroke()` 描边 | 官方示例用 `AcrylicBackgroundFillColorDefaultBrush` 与 `SurfaceStrokeColorDefaultBrush`；库中无弹层 Acrylic，用实色近似背景。描边取官方 `SurfaceStrokeColorDefault`：浅/深色都是 `#66757575`（`Palette::SURFACE_STROKE_DEFAULT`），高对比度取 `SystemColorWindowTextColor`（`p.ink`）。150% DPI 实测四条直边中点：浅色 200、深色 72、高对比度 255。 |
| 卡片内容 | 标题 `Simple Popup`（16 DIP）与 Default `Close` 按钮 | Gallery 示例。实测卡片约 240 × 95 DIP（探针容差 ±4 px）。 |
| 遮罩 | `#4D000000`（浅/深色），高对比度 `p.surface` | `PopupLightDismissOverlayBackground` / `SmokeFillColorDefault`；`CPopup` 的 `LightDismissOverlayMode`。 |
| 放置 | `Auto`：声明位置 + 偏移；有目标时贴目标边缘，越界翻转；全部限制在窗口内 | `Popup::SetPositionFromPlacement`；官方 `ShouldConstrainToRootBounds=true` 约束在根范围内，本库宿主为窗口内 overlay，不提供越出窗口的窗口化弹出。 |

样张中 `Show` 按钮左上为声明位置；默认 `HorizontalOffset=200` 时 `Auto` 卡片左缘为按钮左缘 + 200 DIP、顶缘与按钮顶缘对齐。`--slide` 以 `Show` 按钮为 `PlacementTarget`、`BottomEdgeAlignedLeft`，卡片左缘对齐按钮左缘、顶缘贴按钮底缘；`--near-bottom` 时底部越界翻到按钮上方，`ActualPlacement` 变为 `TopEdgeAlignedLeft`，卡片底缘贴按钮顶缘。

## 状态矩阵

`Popup` 没有自身视觉状态或离散模板状态；外观完全由 `child` 决定。以下是宿主层（挂载、遮罩、命中与焦点）的状态：

| 状态 | 子内容 | 轻关闭遮罩 | 命中与焦点 | 回调 |
| --- | --- | --- | --- | --- |
| Closed | 未挂载 | 未挂载 | 焦点与按压留在窗口内容 | — |
| Open（`transition = None` 或减少动效） | 位于最终位置，`opacity = 1` | `light_dismiss` 且模式 `On` 时显示 | 轻关闭层消费外部按压；弹层内控件接收事件；`light_dismiss` 打开后焦点移入弹层 | `opened`；遮罩按压或 Escape 请求 `on_open_change(false)` |
| Open（`PopupThemeTransition` 播放中） | 从 `(from_horizontal_offset, from_vertical_offset)` 滑向 `(0,0)`，延迟后淡入 | 与子内容同时间线淡入，位移 0 | 同上；命中位置使用最终放置位置 | 同上 |
| Closing（有过渡） | 保持在最终位置（位移归 0），从当前透明度淡出，淡出结束后卸载 | 关闭开始即移除 | 弹层 overlay `pointer_events = None`，不拦截输入；焦点在关闭提交后返回 | `closed` 在关闭开始时触发 |
| Closing（瞬关或减少动效） | 下一次提交卸载 | 关闭开始即移除 | 同上；若 `closed` 回调立即重新打开，旧关闭的回焦与卸载都跳过 | `closed` 在关闭开始时触发 |
| `light_dismiss = false`（任意打开状态） | 同对应打开状态 | 不挂载 | 不消费外部按压、不处理 Escape、不移动或返回焦点 | 仅内容自行请求开合时回调 |
| 打开/关闭途中切到减少动效 | 直接落到终态（打开：位移 0、`opacity = 1`；关闭：卸载） | 按对应终态 | 焦点按对应路径返回 | 不重复触发 |

## 动效

### PopupThemeTransition 拆解

`Popup` 没有默认 `ChildTransitions`，因此默认瞬开瞬关。设置 `PopupThemeTransition` 后使用官方故事板：打开（Load）从 `FromHorizontalOffset` / `FromVerticalOffset` 位移到 0，367 ms、`cubic-bezier(0.1,0.9,0.2,1.0)`；透明度 0 → 1，线性 83 ms，延迟 83 ms，两者在首帧布局完成后同一帧起算。关闭（Unload）忽略偏移、位移保持 0，透明度从当前值线性 83 ms 到 0，结束后卸载。关联遮罩使用同一条打开时间线（位移 0），关闭时不参与淡出。

| 触发 / 起态 → 终态 | 层与属性、起止值、轴心或裁剪 | 延迟、时长、曲线 / 关键帧 | 中断策略、减少动效终态 | 上游依据、实现差异、观测量 |
| --- | --- | --- | --- | --- |
| 关闭 → 打开（`transition = Some`） | 子内容整体：位移 `(FromHorizontalOffset, FromVerticalOffset)` DIP → `(0,0)`；透明度 0 → 1；无缩放、无裁剪；遮罩透明度同步 0 → 1（位移 0） | 位移 367 ms，`cubic-bezier(0.1,0.9,0.2,1.0)`；透明度线性 83 ms，延迟 83 ms；在 `on_layout` 后的下一帧同时启动 | 正在关闭时重新打开：从实时位移/透明度继续到终态，透明度不再等待 83 ms 延迟；减少动效直接 `(0,0)`、`opacity=1`；`generation` 防止旧完成回调卸载新状态 | 上游 `PopupThemeTransition::CreateStoryboardImpl` 的 `TAS_SHOWPOPUP` 与 `CPopup` 关联遮罩；实测 `light` 首次可见 122.8 ms（含 83 ms 延迟与挂载/采样延迟）、淡入 71.9 ms、顶边保持 168、左缘 343→354（向右 11 px 单调，位移持续到 376.8 ms）；`dark` 首次可见 133.4 ms、淡入 60.4 ms、顶边 168、左缘 343→354（向右 11 px，位移持续到 386.3 ms）；`overlay-on` 遮罩与卡片同帧首次变化（122.7 ms）并同帧达到终态（208.1 ms），淡入 85.4 ms。 |
| 打开 → 关闭（有过渡） | 位移保持 `(0,0)`（打开中途关闭时立即落到 0）；透明度当前值 → 0；无缩放；遮罩在关闭开始即移除 | 线性 83 ms，无延迟；淡出结束后卸载 | 从当前透明度淡出；`generation` 取消旧打开任务；关闭途中重新打开按上一行处理；减少动效时下一提交直接卸载 | 上游 Unload 故事板把平移置 0 并线性淡出 83 ms；`CPopup::Close` 在关闭开始移除遮罩。实测 `light` 完整保持到 12.3 ms、样本 `255→253→252→250→248→247→245`、淡出 72.3 ms、84.6 ms 最后可见、96.9 ms 卸载，顶边保持 168；`dark` 淡出 60.3 ms、83.9 ms 最后可见、96.4 ms 卸载；`overlay-on` 背景在 12.3 ms 恢复、卡片完整保持到 24.7 ms 后淡出（相差 12.4 ms，在 15 ms 容差内）、淡出 60.8 ms、85.5 ms 最后可见、97.2 ms 卸载。 |
| 关闭 → 打开（`transition = None`） | 子内容直接出现在最终位置，透明度 1 | 0 ms，瞬切 | 无动画；减少动效相同 | 官方 `Popup` 默认无 `ChildTransitions`；`no-transition` 实测首可见帧 29.0 ms 即终态，关闭 17.0 ms 仍为终态、28.1 ms 前卸载，无中间透明度帧。 |
| 打开 ↔ 关闭（减少动效，有过渡） | 与瞬切相同：打开直接终态，关闭直接卸载 | 0 ms | 无动画；运行中切换减少动效立即落到对应终态 | 减少动效时跳过位移与淡入淡出；`reduced-motion` 实测首可见帧 10.9 ms 即终态，关闭 0.0 ms 终态、11.8 ms 前卸载。 |
| 默认样张水平位移（`Auto`，`FromHorizontalOffset=-50`） | 卡片从按钮侧 50 DIP 向左的起点滑到最终位置，`x` 到 0；淡入与遮罩规则同上 | 位移 367 ms 同曲线；透明度 83 ms + 83 ms 延迟 | 同打开/关闭中断；减少动效直接终态 | `TAS_SHOWPOPUP` 以 `FromHorizontalOffset` 为起点；官方旧文档建议弹层位移 50 DIP 并从触发方向进入，样张卡片位于按钮右侧，因此从左侧滑入。`light` / `dark` 实测左缘 343→354（向右 11 px 单调），顶边保持 168。 |
| `--slide` 向下位移（`BottomEdgeAlignedLeft`，`FromVerticalOffset=-50`） | 卡片从目标侧上方 50 DIP 滑入，`y` 到 0；淡入与遮罩规则同上 | 位移 367 ms 同曲线；透明度 83 ms + 83 ms 延迟 | 同打开/关闭中断；减少动效直接终态 | `TAS_SHOWPOPUP` 以 `FromVerticalOffset` 为起点。实测首可见顶边 204 → 终态 216（向下 12 px，单调），淡入 81.6 ms，位移持续到 404.4 ms（首可见后 275.3 ms）；关闭顶边保持 216、淡出 60.9 ms、97.7 ms 卸载。 |
| `--near-bottom` 翻转后向上位移（`TopEdgeAlignedLeft`，`FromVerticalOffset=+50`） | 卡片翻到目标上方，从目标侧下方 50 DIP 向上滑入；淡入与遮罩规则同上 | 同上 | 同上 | 实测首可见顶边 612 → 终态 602（向上 10 px，单调），淡入 60.3 ms，位移持续到 293.3 ms（首可见后 144.6 ms）；关闭顶边保持 602、淡出 72.0 ms、99.3 ms 卸载。 |

### 实现要点与容差

- 弹层不是独立的 `NshPopup` 窗口，而是挂在主窗口内的 `overlay().inset_0()` 上：声明节点是零尺寸视图，`watch_measure` 读取其根坐标与根窗口尺寸，`watch_measure` 读取目标矩形，子内容包装层的 `on_layout` 读取实际宽高。放置结果由 `place_popup` 计算后，包装层用绝对 `left` / `top` 定位，而不是 CSS `translate`——NSH 0.11.1 的命中测试不计 CSS 变换，绝对定位保证绘制与命中一致；`PopupThemeTransition` 的位移只用于视觉动画。
- 打开动画首帧先设为起始偏移与 `opacity = 0`，在 `on_layout` 得到非零尺寸后经 `request_animation_frame` 启动位移与带延迟透明度，避免布局未完成时在错误位置播放；`generation` 记录每次开合，旧异步完成回调不能覆盖新状态。
- 关闭时先把位移 `set(0)` 再让透明度从当前值向 0；淡出结束且代号匹配才清除 `closing` / `positioned` / `mounted`。瞬关/减少动效时保留挂载到 `after_render` 回焦后再卸载，避免同一提交内焦点目标丢失；`after_render` 回调先检查当前是否已重新打开，并在 `generation` 与 `closing` 仍属于本次关闭时才卸载，重新打开后旧关闭不再回焦或卸载新弹层。有过渡的关闭同样只在仍关闭时回焦。
- 探针按 `PrintWindow` 帧记录时间与像素，时间以点击前的 `perf_counter` 为起点，受采样线程、挂载延迟与 150% DPI 像素取整影响：
  - 打开首次可见延迟 `>= 40 ms` 用于发现 83 ms 透明延迟缺失或错位，不宣称等于 83 ms；实测 122–149 ms 包含延迟、挂载与采样阻塞。
  - 淡入时长阈值 `40..260 ms` 且至少两个中间透明度值（官方 83 ms，实测 60–86 ms）。
  - 探针同时沿顶边（固定列向下扫）与左边（固定行向右扫）记录位置：水平位移（`right`/`left`）检查左缘方向、单调性、至少 3 个不同位置、可见位移持续到淡入完成后至少 20 ms，且顶边漂移 `<= 1 px`；垂直位移（`down`/`up`）检查顶边方向、单调性、至少 3 个不同位置，且左缘漂移 `<= 1 px`；实测首可见时已因快启曲线走完大部分 50 DIP 行程，因此只断言方向、单调、中间位置与持续时间，不要求采到原始 50 DIP 起点。
  - 关闭检查完整帧在前、连续挂载不闪烁、透明度非增、淡出时长 `30..260 ms`、淡出期间顶边与左缘漂移都 `<= 2 px`、淡出结束后 `<= 350 ms` 卸载。
  - 边框检查在卡片四条直边中点（避开 8 DIP 圆角）各取 ±3 px 带，要求存在与预期值相差 `<= 2` 的像素：浅色 `200`（`#66757575` 叠白）、深色 `72`（叠 `#292929`）、高对比度 `255`（`ink`）。
  - 遮罩打开要求背景由画布色降到 `#4D000000` 合成色（浅色 243 → 170）、至少两个中间背景样本、与子内容同帧开始（±40 ms）和同帧完成（±40 ms）；关闭要求遮罩在子内容淡出前恢复且淡出期间不再变化，子内容最终卸载。
- 未在真实 WinUI 环境逐帧采集同一操作的参考视频；上游参数来自固定提交 `144a053` 的 XAML、`Popup_Partial.cpp`、`CPopup`、`PopupThemeTransition` 与 `ThemeAnimations` 故事板。

## 键盘、焦点与辅助技术

- `light_dismiss = true` 时，打开后经 `after_render` 调用弹层容器 `focus()`，焦点进入弹层（探针确认没有控件聚焦时焦点集合为空且不留在触发按钮）；关闭提交时 `return_focus` 把焦点还给 `focus_return`，否则 `placement_target`，两者都没有则 `blur()`。探针确认 `Close`、外部按压、空白处按压、Escape 关闭后焦点都回到 `Show Popup (using Offset)`。`closed` 回调内立即重新打开时，旧关闭排队的回焦被跳过，焦点留在新打开的弹层，之后再次关闭仍能正常返回。`light_dismiss = false` 时打开/关闭都不移动焦点（探针确认关闭后焦点不在 `Show`）。
- `Escape` 只在 `light_dismiss = true` 时通过弹层 `on_cancel` 请求关闭；没有轻关闭时 Escape 留给窗口。
- 轻关闭层是 `focusable(false)`、`accessibility_elements_hidden(true)` 的遮罩，不进入 Tab 顺序也不重复暴露；弹层内容保持调用方的 UIA 角色与名称。`child` 内控件在打开时正常出现在 UIA 树中（探针用 `Simple Popup`、`Close`、标题与滑块读取状态）。
- 弹层容器在 `light_dismiss = true` 时 `focusable(true)`，没有轻关闭时不可聚焦；`Popup` 本身不额外提供 UIA 角色或 `ExpandCollapsePattern`（WinUI `Popup` 也不暴露为独立控件），开合状态由调用方的触发器或样张读数呈现。

## 已知限制与偏差

- **宿主与约束**：弹层由窗口内 overlay 承载，始终限制在窗口内容范围内；不创建独立原生窗口，不提供 `ShouldConstrainToRootBounds` 属性，也不绘制系统弹层阴影或 Acrylic。官方窗口化弹出可以越出根窗口并带主题阴影，本库的越界处理是翻转（在窗口内重新放置），不是向窗口外延伸。多显示器、负坐标与窗口跨屏场景未验证。
- **偏移与翻转**：`HorizontalOffset` / `VerticalOffset` 在翻转之后加入（与 WinUI arrange 阶段一致），不参与越界判断；因此大偏移可以把卡片推出窗口边界（样张 `HorizontalOffset` 最大 500 DIP 时仍按声明位置 + 偏移放置）。
- **默认过渡**：`Popup` 没有默认 `ChildTransitions`，`transition` 默认为 `None`；只支持 `PopupThemeTransition`，不提供任意 `TransitionCollection`、其他主题过渡或 `IsOpen` 动画的组合。
- **遮罩**：`Auto` 在桌面等同 `Off`，没有 Xbox 设备检测；高对比度用主题 `surface` 近似系统窗口色，未在真实系统高对比度主题下逐像素核对。关闭时遮罩立即移除、不淡出，遵循 `CPopup::Close`，与子内容退场不同步。
- **焦点返回**：WinUI 恢复打开前的焦点元素；NSH 不能查询该元素，因此增加 `focus_return` 扩展，未设置时回退到 `placement_target`，两者都没有时关闭后失焦而不是恢复到任意先前控件。
- **命中与过渡**：过渡位移只影响绘制；命中测试始终按最终放置位置。快速连续开合或极短过渡下，采样可能错过首帧，探针会重测一次并保留完整轨迹，不修改断言。
- **平台未验证**：只在 Windows 11 x64 150% DPI 实测；macOS 仅通过源码静态检查，未交叉编译或运行真实窗口；未验证真实系统减少动效开关（仅主题强制）、屏幕阅读器完整朗读、IME、触摸、RTL 样张与窄窗口长文本。

## 样张

```sh
cargo run --locked -p fluent-nsh-showcase --bin popup
```

独立样张复刻 WinUI Gallery `PopupPage.xaml`：标题 `Popup` 与说明文字，`Show Popup (using Offset)` 按钮，240 DIP 最小宽卡片（`Simple Popup` 标题、`Close` 按钮，内边距 16、间距 8、圆角 8、1 DIP `SurfaceStrokeColorDefault` 描边），以及 `IsLightDismissEnabled` 开关、`HorizontalOffset`（-100..500，步长 10，默认 200）、`VerticalOffset`（-100..100，步长 10，默认 0）滑块和 `IsOpen`、`Opened`、`Closed`、`ActualPlacement`、`HorizontalOffset`、`VerticalOffset` 读数。默认播放 `PopupThemeTransition` 并从按钮侧水平滑入 50 DIP（`FromHorizontalOffset=-50`），因此浅/深色下都能看到开合动效：打开为 50 DIP 位移 + 延迟 83 ms 后 83 ms 淡入，关闭为 83 ms 淡出；`--no-transition` 为 Gallery 的瞬切。参数：`--slide`（目标 `BottomEdgeAlignedLeft`、`FromVerticalOffset=-50`）、`--no-light-dismiss`、`--overlay-on`（`LightDismissOverlayMode="On"`）、`--near-bottom`（顶部留白 360 DIP 把按钮推到窗口底部附近以验证翻转与向上位移）。测试仅使用这个独立样张，不构建、不启动旧 Gallery。

控件默认仍保持 WinUI 的 `transition = None`；Gallery 示例本身没有 `ChildTransitions`，Learn 的 `AnimatedPopup` 也只写 `<PopupThemeTransition />`（默认偏移 0，仅淡入淡出）。样张为了在浅/深色下可见地展示官方故事板，显式设置 50 DIP 位移；官方文档说明弹层位移通常取 50 DIP 并从触发方向进入。

## 验证

- Rust 无窗口单测 `cargo test --locked -p fluent-nsh --lib popup` 覆盖：默认值、全部 13 种放置模式（LTR 与 RTL）、越界翻转与二次翻转、偏移在翻转后加入、`ActualPlacement` 事件、打开/关闭与事件次数、轻关闭外部按压消费与 Escape、焦点移入与返回、无轻关闭时不拦截、减少动效、PopupThemeTransition 常量与位移/透明曲线采样；`reopening_in_closed_keeps_an_instant_popup_mounted` 与 `reopening_in_closed_keeps_focus_for_the_next_close` 覆盖瞬关后在 `closed` 回调内立即重开时旧 `after_render` 不卸载新弹层、不抢走焦点，以及再次关闭仍把焦点还给目标；`cargo test --locked -p fluent-nsh --lib surface_stroke` 覆盖 `SurfaceStrokeColorDefault` 浅/深色 `#66757575` 与高对比度 `ink`。
- Windows 原生探针（不移动真实鼠标、不激活窗口，全部通过 `PostMessageW`、UIA 读取和 `PrintWindow` 窗口截图）：

```sh
python scripts/windows/smoke_popup.py \
  --exe target/debug/popup.exe \
  --out target/popup-smoke-final
```

九个用例：`light`（初始读数、水平滑入/淡入与淡出轨迹、`SurfaceStrokeColorDefault` 边框像素、焦点、开关禁用、几何、轻关闭外部按压/空白按压/内容按压/滑块消费/Escape、回调次数）、`dark`（水平滑入、深色边框 72）、`high-contrast-preview`（黑底、白 1 DIP 边框、Escape）、`reduced-motion`、`no-transition`、`slide`（目标对齐与向下位移轨迹）、`overlay-on`（遮罩与卡片同步淡入、关闭时遮罩先恢复）、`no-light-dismiss`（滑块穿透与弹层跟随偏移、Escape/空白不关闭、焦点不返回）、`near-bottom`（翻转到目标上方与向上位移轨迹）。轨迹与截图保存在 `target/popup-smoke-final/<case>/`（本地产物，不入库）。
- 定向反例 `python scripts/windows/test_smoke_popup.py` 共 30 项，验证错误方向（含水平左右）、反向位移、垂直/水平位移期间另一轴漂移、缺少中间位置、缺少 83 ms 延迟、缺少淡入、关闭时移动（含横向）、关闭无淡出、淡出变亮、闪烁、卸载过晚、瞬切仍有淡入淡出、遮罩未出现、遮罩与子内容不同步、遮罩随子内容淡出等都能让断言失败。

实际环境、命令结果、动画时间和未验证项见 [Windows 验证记录](../validation-windows.md)。
