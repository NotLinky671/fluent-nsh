# TeachingTip

[Learn](https://learn.microsoft.com/windows/apps/design/controls/dialogs-and-flyouts/teaching-tip) · [Gallery](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/TeachingTip/TeachingTipPage.xaml) · [WinUI 源码](https://github.com/microsoft/microsoft-ui-xaml/tree/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/TeachingTip) · [默认模板](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/TeachingTip/TeachingTip.xaml) · [主题资源](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/TeachingTip/TeachingTip_themeresources.xaml)

`fluent_teaching_tip` 是 WinUI `TeachingTip` 的临时提示：带目标的提示用尾巴指向目标，无目标的提示贴在窗口边缘；支持标题/副标题/图标、任意内容、边缘贴合的 Hero 内容、Action 与 Close 页脚按钮，以及可选的轻关闭（点击外部或 Escape 关闭、磨砂临时背景、打开时聚焦页脚按钮）。打开围绕尾巴轴心从 1% 缩放到 100%（300 ms），关闭缩放到 `20/w, 20/h` 后卸载（200 ms），全程不做透明度淡出；减少动效时即时打开/关闭。

源码在 [`src/controls/teaching_tip.rs`](../../src/controls/teaching_tip.rs)，无窗口单测在 [`src/controls/teaching_tip/tests.rs`](../../src/controls/teaching_tip/tests.rs)，独立样张在 [`showcase/src/bin/teaching_tip.rs`](../../showcase/src/bin/teaching_tip.rs)，非交互 Windows 探针在 [`scripts/windows/smoke_teaching_tip.py`](../../scripts/windows/smoke_teaching_tip.py)。实测记录见 [Windows 验证记录](../validation-windows.md)。

## 入口与参数

### `fluent_teaching_tip`

```rust
fluent_teaching_tip(
    settings: TeachingTipSettings,
    events: TeachingTipEvents,
) -> impl IntoElement
```

### `fluent_teaching_tip_with_open`

```rust
fluent_teaching_tip_with_open(
    settings: TeachingTipSettings,
    open: impl Into<Prop<Option<bool>>>,
    default_open: bool,
    events: TeachingTipEvents,
) -> impl IntoElement
```

`open` 是受控开合值：`Some(open)` 以调用方为准，`None` 时组件在本地应用请求；`default_open` 只初始化非受控状态，`on_open_change` 在拟改变开合时收到请求。非受控入口等价于 `open = None`、`default_open = false`、空 `on_open_change`。提示本身渲染在宿主窗口的 overlay 中，不是独立原生弹窗。

### `TeachingTipSettings`

| 字段 | 类型 / 默认值 | 对应 WinUI 属性与说明 |
| --- | --- | --- |
| `title` | `Prop<Option<SharedString>>`，`None` | `Title`。14 DIP Semibold / 20 行高；空串隐藏。同时作为提示 Group 的无障碍名称。 |
| `subtitle` | `Prop<Option<SharedString>>`，`None` | `Subtitle`。14 DIP Regular / 20 行高；空串隐藏。 |
| `icon` | `Prop<Option<SharedString>>`，`None` | `IconSource`。本库取 Fluent 图标目录名（如 `"arrow_sync"`），以 20 DIP Regular 绘制，与标题/副标题文本块垂直居中；`None` 隐藏。 |
| `content` | `Option<Rc<dyn Fn() -> AnyElement>>`，`None` | `Content`。标题行下方的主内容，顶部间距 12 DIP；工厂在挂载时调用一次。 |
| `hero_content` | `Option<Rc<dyn Fn() -> AnyElement>>`，`None` | `HeroContent`。贴边内容，放在内容根顶部或底部，不参与非 Hero 区的滚动。 |
| `action_button_content` | `Prop<Option<SharedString>>`，`None` | `ActionButtonContent`。页脚左按钮（Default 按钮外观）；`None` 隐藏。 |
| `close_button_content` | `Prop<Option<SharedString>>`，`None` | `CloseButtonContent`。页脚右关闭按钮；`None` 隐藏。 |
| `preferred_placement` | `Prop<TeachingTipPlacementMode>`，`Auto` | `PreferredPlacement`。14 种模式：`Auto`、`Top`、`Bottom`、`Left`、`Right`、`TopRight`、`TopLeft`、`BottomRight`、`BottomLeft`、`LeftTop`、`LeftBottom`、`RightTop`、`RightBottom`、`Center`。 |
| `hero_content_placement` | `Prop<TeachingTipHeroContentPlacementMode>`，`Auto` | `HeroContentPlacement`。`Auto` 按实际尾巴方向选：Bottom 族放底部，其余放顶部；也可固定 `Top` / `Bottom`。 |
| `tail_visibility` | `Prop<TeachingTipTailVisibility>`，`Auto` | `TailVisibility`。`Auto` 仅带目标时显示；`Visible` 无目标也按实际位置显示；`Collapsed` 永不显示。 |
| `placement_margin` | `Prop<EdgeInsets>`，四边 0 | `PlacementMargin`。目标侧按 `Left, Top, Right, Bottom` 推开提示；无目标时参与窗口边缘与居中计算。 |
| `should_constrain_to_root_bounds` | `Prop<bool>`，`true` | `ShouldConstrainToRootBounds`。为真时按目标周围可用空间做放置回退；为假直接采用首选模式。 |
| `is_light_dismiss_enabled` | `Prop<bool>`，`false` | `IsLightDismissEnabled`。启用时使用临时 Acrylic 表面、铺满窗口的轻关闭挡板、Escape 关闭，并在打开后聚焦页脚第一个按钮。 |
| `target` | `Option<ElementRef>`，`None` | `Target`。同一窗口内的元素引用；`None` 时贴窗口边缘放置且默认无尾巴。 |

带链式构造器：`.new()`, `.title(...)`, `.subtitle(...)`, `.icon(...)`, `.content(...)`, `.hero_content(...)`, `.action_button_content(...)`, `.close_button_content(...)`, `.preferred_placement(...)`, `.hero_content_placement(...)`, `.tail_visibility(...)`, `.placement_margin(...)`, `.should_constrain_to_root_bounds(...)`, `.is_light_dismiss_enabled(...)`, `.target(...)`。

### 事件与回调语义

| 事件 | 类型 | 触发时机 |
| --- | --- | --- |
| `on_open_change` | `Fn(bool)` | 每次拟改变开合（点击 Show/调用受控值、关闭按钮、轻关闭、放置不下）时请求新值；受控 `Some(open)` 由调用方决定是否接受。 |
| `on_action_button_click` | `Fn()` | 点击页脚 Action 按钮；提示保持打开（与 WinUI 一致）。 |
| `on_close_button_click` | `Fn()` | 点击页脚 Close 或标题右上角关闭按钮，先于关闭流程。 |
| `on_closing` | `Fn(TeachingTipCloseReason) -> bool` | 真正开始关闭前调用，返回 `true` 取消关闭并回到打开；放置不下直接关闭时只通知、不采纳取消。 |
| `on_closed` | `Fn(TeachingTipCloseReason)` | 关闭动画结束并卸载后（减少动效为立即）调用。 |
| `on_opened` | `Fn()` | 展开动画结束后调用（减少动效为立即）；展开途中被关闭或重开时不触发旧任务。 |

`TeachingTipCloseReason`：`CloseButton`（页脚 Close 或标题关闭按钮）、`LightDismiss`（轻关闭挡板或 Escape）、`Programmatic`（调用方改开合或放置不下）。页脚按钮与标题关闭按钮的可见性完全按官方 `UpdateButtonsState`：有 Action 且有 Close → 两个页脚按钮；有 Action 且轻关闭（无 Close）→ 仅 Action；有 Action（非轻关闭、无 Close）→ Action + 标题关闭；有 Close → 仅 Close 页脚；无按钮且轻关闭 → 无按钮；无按钮且非轻关闭 → 标题关闭。轻关闭时标题关闭按钮按官方 `FooterCloseButton` 状态隐藏。

## 样式与几何

| 项 | 值 | 依据 |
| --- | --- | --- |
| 内容根尺寸 | 宽最小 304 / 最大 320 DIP，高最小 24 / 最大 504 DIP；样张内容根 320×65.33（示例 1）、320×110（示例 2）、320×293.33（示例 3） | 模板外层 Grid 与 `TailOcclusionGrid` 的 `TeachingTipMinWidth=320`、`TeachingTipMaxWidth=336`、`TeachingTipMinHeight=40`、`TeachingTipMaxHeight=520`；内容根在 `TailOcclusionGrid` 的第 1–3 列/行、四边各让出 8 DIP 尾巴槽，因此为包装层尺寸减 16 DIP；探针 150% DPI 实测 480×98 / 480×165 / 480×440 px。 |
| 内容根外观 | 圆角 8 DIP、1 DIP `SurfaceStrokeColorDefault` 描边（`#66757575`，亮/暗一致；高对比度为窗口文字色）、内边距 12 DIP、32 DIP 主题阴影；常规背景三级底色 `#F9F9F9` / `#282828` | 模板 `OverlayCornerRadius=8`、`TeachingTipContentBorderThicknessUntargeted=1,1,1,1`、`TeachingTipBorderBrush=SurfaceStrokeColorDefaultBrush`、`TeachingTipContentMargin=12` 与 `TeachingTipBackgroundBrush`；官方模板对全部放置模式都使用四边 1 DIP 描边。探针亮色内部 `(249,249,249)`、顶边描边行亮度 196；暗色内部 `(40,40,40)`、描边行 71；高对比度预览为画布色 `(0,0,0)`、描边行 255、无阴影。 |
| 尾巴遮挡网格 | 内容根外加 8 DIP 四边内边距的包装层（`tailOcclusionGrid`），放置与居中按包装层尺寸计算 | `TeachingTip.cpp` 的 `m_tailOcclusionGrid.ActualWidth/Height`；示例 1 包装层 336×81.33 DIP，示例 2 336×126 DIP。 |
| 尾巴几何 | 三角形长边 20 DIP、可见短边 8 DIP（几何短边 10 DIP 扣 2 DIP 遮挡）、与内容根边距 10 DIP；填充常规为三级底色 / 轻关闭为实色回退，描边 `SurfaceStrokeColorDefault`，斜边在内容根外缘收口、不进入卡片内部 | 模板 `TailPolygon` 的 `Points="0,0 10,10 20,0"`（旋转方向同理）、`TeachingTipTailShortSideLength=8`、`TeachingTipTailMargin=10`、`s_tailOcclusionAmount=2`；`tail_box` 按 13 种非 `Auto` 位置把尾巴放在包装层四边对应槽内，`Auto` 不渲染。 |
| 标题关闭按钮 | 外层 40×40 DIP 透明命中区，贴内容根（无 Hero 时）或非 Hero 区（Hero 在顶部时）右上角；内部 32×32 DIP 可见按钮（四边 4 DIP 内缩），圆角 4、1 DIP 描边；静止透明、悬停 `subtle_fill_hover` 填充与描边、按下 `subtle_fill_pressed` 填充与描边且前景 `muted`；高对比度静止 `ButtonFace` / `ButtonText`，悬停与按下 `HighlightText` 填充、`Highlight` 描边与前景 | 模板 `AlternateCloseButtonStyle`：Button 40×40、Padding=4、BorderThickness=1、CornerRadius=`ControlCornerRadius`=4、BackgroundSizing=InnerBorderEdge，内容字形 `E711` 16 DIP；探针示例 1 实测 UIA 命中区 60×59 px（40 DIP），示例 3 位于 Hero 下沿 y=366；单测核对外层 40×40 与内层 32×32 帧尺寸及各状态色。 |
| 页脚按钮 | 高 32 DIP（探针实测约 143×32 DIP），Action 在左、Close 在右，等宽两列，按钮间距 8 DIP，行上边距 12 DIP，左右与底部内边距 12 DIP | 模板按钮行两列 `*`，`TeachingTipButtonPanelMargin=0,12,0,0`、`TeachingTipLeftButtonMargin=0,12,4,0`、`TeachingTipRightButtonMargin=4,12,0,0`（上边距 12，两按钮相对边距各 4 合成 8 DIP 间距），外层 `TeachingTipContentMargin=12`；探针示例 2 两个按钮各 214×48 px，位于内容根底部。 |
| 轻关闭表面 | `acrylic_enabled && light_dismiss` 时内容根透明并叠加 `acrylic_style` 与 `acrylic_texture`，尾巴用 `ACRYLIC_FALLBACK`；系统关闭透明效果、高对比度或无法启用时用 `ACRYLIC_FALLBACK` 实色 | 模板 `TeachingTipTransientBackground`；探针亮色轻关闭内部众数 `(248,248,248)`、暗色 `(42,42,42)`、高对比度 `(0,0,0)`（无 Acrylic）。 |
| 高对比度预览 | 内容根与尾巴填充画布色，1 DIP 白色描边（`SurfaceStrokeColorDefault` 映射到窗口文字色），无阴影，轻关闭也禁用 Acrylic | 模板高对比度资源；探针 `high-contrast-preview` 实测内部与尾巴 `(0,0,0)`、顶边描边行亮度 255、右侧与下方均无阴影。 |

### 放置公式

- **带目标**（目标矩形以内容区左上角为原点，`tip_w/tip_h` 为包装层尺寸，`offset` 为 `PlacementMargin`，`MinimumTipEdgeToTailCenter = 28` DIP）：
  - `Top`/`Bottom`：水平居中 `(2x + w − tip_w)/2`，垂直在目标上方 `y − tip_h − offset.top` 或下方 `y + h + offset.bottom`。
  - `Left`/`Right`：垂直居中 `(2y + h − tip_h)/2`，水平在目标左侧 `x − tip_w − offset.left` 或右侧 `x + w + offset.right`。
  - `TopRight`/`BottomRight`：水平 `targetCenterX − 28`；`TopLeft`/`BottomLeft`：水平 `targetCenterX − tip_w + 28`；垂直同 `Top`/`Bottom`。
  - `LeftTop`/`RightTop`：垂直 `targetCenterY − tip_h + 28`；`LeftBottom`/`RightBottom`：垂直 `targetCenterY − 28`；水平同 `Left`/`Right`。
  - `Center`：水平居中，垂直 `targetCenterY − tip_h − offset.top`。
- **无目标**（`tip_w/tip_h` 为包装层尺寸，窗口边缘留 24 DIP）：`Auto`/`Bottom` 贴底 `H − (tip_h + 24 + offset.bottom)`，水平居中 `(W − tip_w)/2 + offset.left − offset.right`；`Top` 贴顶 `24 + offset.top`；`Left`/`Right` 对应贴左/贴右；其余角/边组合按同一 `near`/`far` 规则取两边；`Center` 居中。
- **可用性与回退**：`should_constrain_to_root_bounds` 为真且带目标时按官方 `DetermineEffectivePlacementTargeted` 计算 14 种模式可用性（目标越界、宽度/高度不足、Hero 方向与尺寸限制、`MinimumTipEdgeToTailCenter` 边界检查），按官方旋转后的回退顺序取第一个可用模式；全部不可用标记放置不下：已打开则请求关闭，未打开则直接触发 `Closing`/`Closed` 并回到关闭。无目标且窗口大于内容时取 `Bottom`，否则取 `Top` 并标记放置不下。打开期间已选定的有效方向只在当前仍可用时保持；窗口尺寸、目标位置、首选方向、约束、RTL、Hero 或内容尺寸变化后重新验证其可用性，不再可用则按回退顺序重选并更新缓存，全部方向不可用时请求关闭（未打开时走 `Closing`/`Closed`）。RTL 时水平方向按 WinUI 规则镜像。样张示例 3（Hero、首选 Bottom、目标靠窗口底部）按官方回退落到 `TopRight`。
- **Hero 方向**：`Auto` 时 Bottom 族尾巴（`Bottom`/`BottomLeft`/`BottomRight`/`LeftBottom`/`RightBottom`）把 Hero 放底部，其余放顶部；`Top`/`Bottom` 固定。
- **轴心**（包装层坐标，`w/h` 为包装层尺寸，`edge = 8 + 10 + 1 = 19`）：`Auto` `(w/2, h/2)`；`Top` `(w/2, h−8)`；`Bottom` `(w/2, 8)`；`Left` `(w−8, h/2)`；`Right` `(8, h/2)`；`TopRight` `(19, h−8)`；`TopLeft` `(w−19, h−8)`；`BottomRight` `(19, 8)`；`BottomLeft` `(w−19, 8)`；`LeftTop` `(w−8, h−19)`；`LeftBottom` `(w−8, 19)`；`RightTop` `(8, h−19)`；`RightBottom` `(8, 19)`；`Center` `(w/2, h−8)`。与官方 `UpdateTail` 写入 `CenterPoint` 的值一致。

### 轻关闭、焦点与无障碍

- 启用 `is_light_dismiss_enabled` 时，提示挂载后在内容与提示之上覆盖一层全窗口透明挡板（`pointer_events: Auto`、无障碍隐藏）；点击挡板任意位置或按 Escape 以 `LightDismiss` 请求关闭。挡板在关闭动画期间继续拦截输入但忽略重复关闭请求；提示本体在 `closing` 时 `pointer_events: None`。
- 轻关闭提示打开并定位后聚焦页脚第一个按钮：有 Action 聚焦 Action，否则有 Close 聚焦 Close；没有页脚按钮时按官方 `UpdateButtonsState` 也不显示标题关闭按钮，因此没有可聚焦元素。非轻关闭提示不主动聚焦。
- 提示内容根是 `AccessibilityRole::Group`，名称为当前 `title`；页脚按钮为普通 Fluent 按钮，标题关闭按钮名称为 `Close`；图标、尾巴、Acrylic 纹理与挡板标记为无障碍隐藏。未实现官方 `RaiseWindowOpenedEvent`/`RaiseWindowClosedEvent` 通知、F6 焦点循环与关闭后回焦先前元素。

## 动效

WinUI `TeachingTip` 没有 XAML `Storyboard` 或 `ThemeTransition`；展开/收起由 `TeachingTip.cpp` 的 `CreateExpandAnimation`/`CreateContractAnimation` 用 Composition 关键帧驱动。缩放目标为 `m_tailOcclusionGrid`（模板定义时还包括 `m_tailEdgeBorder`），轴心为 `UpdateTail` 设置的 `CenterPoint`；`Scale` 向量动画从 `(min(0.01, 20/Width), min(0.01, 20/Height), 1)` 到 `(1, 1, 1)`（宽高取 `TailOcclusionGrid` 实际尺寸，未知时回退 `s_defaultTipHeightAndWidth = 320`），时长 `m_expandAnimationDuration{300ms}`，曲线 `cubic-bezier(0.1, 0.9, 0.2, 1.0)`；收起从 `(1, 1, 1)` 到 `(20/Width, 20/Height, 1)`，时长 `m_contractAnimationDuration{200ms}`，曲线 `cubic-bezier(0.7, 0, 1, 0.5)`，末态不夹到 1，因此窄而高的提示末态非等比。官方另用两条 `Translation` 动画插值内容根阴影高度：展开把 `ContentRootGrid` 的 `Translation.Z` 从当前值动到 `m_contentElevation = 32`，收起动到 `0.01`（规避内部裁剪问题），曲线与时长和缩放相同；缩放与高度动画放进同一个 `ScopedBatch`，批次完成才触发 `Opened` 或 `ClosePopup`。`OnIsOpenChanged` 与 `ClosePopupWithAnimationIfAvailable` 都先检查 `SharedHelpers::IsAnimationsEnabled()`，关闭动画时跳过动画直接到终态。本库只绑定 `ScaleX`/`ScaleY`，外层 `opacity` 仅用于定位完成前隐藏首帧（0 → 1 离散切换，不是淡入）；阴影是内容根上静态的 32 DIP 主题阴影，随包装层一起缩放，不单独插值高度。按钮悬停/按下为离散样式切换，无 `BrushTransition`。

| 触发 / 起态 → 终态 | 层与属性、起止值、轴心或裁剪 | 延迟、时长、曲线 / 关键帧 | 中断策略、减少动效终态 | 上游依据、实现差异、观测量 |
| --- | --- | --- | --- | --- |
| 提示打开，关闭 → 打开 | 包装层 `ScaleX/ScaleY` 从 `(min(0.01, 20/w), min(0.01, 20/h))` 到 `(1, 1)`，围绕放置模式的轴心（示例 1 为内容根左缘垂直中心 `(268, 235)`）；不改变透明度、位置、描边或阴影；本库不单独动画阴影高度 | 300 ms，`cubic-bezier(0.1, 0.9, 0.2, 1.0)`；定位完成、首次测量稳定后启动 | 展开途中关闭：取消展开任务、不触发 `on_opened`，从实时比例开始收起；展开途中再次打开：不重复挂载；减少动效：首帧直接 1.0 并立即触发 `on_opened` | `TeachingTip.cpp` 的 `CreateExpandAnimation`/`StartExpandToOpen`/`UpdateTail`（`m_expandAnimationDuration=300ms`、`m_expandEasingFunction` 控制点 `(0.1,0.9)`/`(0.2,1.0)`、`s_defaultTipHeightAndWidth=320`）；官方同时动画 `ContentRootGrid` 的 `Translation.Z` 到 32，本库用静态 32 DIP 阴影近似。探针 `light` 示例 1（150% DPI，最终复验）：点击后 51.3 ms 首次可见，4 个中间比例，743.9 ms 稳定到 1.0；按官方曲线拟合启动偏移 50.5 ms、RMS 0.0413、7 帧拟合；所有可见帧内容区底色保持 `(249,249,249)` 无淡入。 |
| 点击关闭按钮 / 轻关闭挡板 / Escape / 程序关闭，打开 → 关闭 | 包装层 `ScaleX/ScaleY` 从实时值到 `(20/w, 20/h)`（示例 1 包装层 336×81.33 DIP → `(0.0595, 0.2459)`），围绕同一轴心；关闭期间提示 `pointer_events: None`，挡板仍拦截；动画结束后卸载并触发 `on_closed`；本库不单独动画阴影高度 | 200 ms，`cubic-bezier(0.7, 0, 1, 0.5)`；从关闭请求提交开始 | 收起途中再次打开：取消收起任务与 `on_closed`，从实时比例继续展开到 1.0，展开结束再触发 `on_opened`；收起途中重复关闭请求忽略；减少动效：立即卸载并触发 `on_closed` | `TeachingTip.cpp` 的 `CreateContractAnimation`/`StartContractToClose`（`m_contractAnimationDuration=200ms`、`m_contractEasingFunction` 控制点 `(0.7,0.0)`/`(1.0,0.5)`、末态表达式 `20.0 / Width` 与 `20.0 / Height`）；官方同时动画 `Translation.Z` 到 `0.01`，本库用静态阴影近似。探针 `light` 示例 1：最后可见 220.2 ms（比例 0.0605/0.2245），269.5 ms 卸载、2 个中间比例；按官方曲线拟合启动偏移 17.0 ms、RMS 0.0045、4 帧拟合；所有可见帧底色保持三级底色。 |
| 展开途中关闭（轻关闭 Escape 或关闭按钮） | 取消进行中的展开；收起从实时比例到 `(20/w, 20/h)`；`on_opened` 不触发，`on_closed` 以请求原因触发一次 | 收起 200 ms，同曲线；取消展开任务 | 旧展开任务的代号失配，不覆盖关闭状态；最终卸载且不重新挂载 | 官方 `CreateContractAnimation` 的 0.0 关键帧固定 `(1, 1, 1)`；本库从实时比例接续以避免跳变。探针 `light` 示例 2：点击 Show 后 70 ms 按 Escape，`Opened` 保持 3、`Closed: light-dismiss`，提示卸载；0.45 s 后仍保持关闭。 |
| 收起途中再次打开 | 停止收起，从实时比例继续展开到 `(1, 1)`；不卸载，`on_closed` 不触发，展开结束再触发 `on_opened` | 展开 300 ms，同曲线（从实时比例起） | 旧收起任务代号失配，不执行卸载；新展开结束后 `Opened` 递增一次 | 官方展开 0.0 表达式关键帧固定从 `min(0.01, 20/w)` 重新开始；本库从实时比例接续。探针 `light` 示例 1：点击标题关闭 90 ms 后再次点击 Show，保持 `Open: true`、`Closed: close-button`，展开完成后 `Opened: 3`，几何仍为 320×65.33 DIP；随后正常关闭卸载。 |
| 减少动效 | 打开直接到 `(1, 1)`，关闭直接卸载；无缩放中间帧 | 0 ms | 立即触发 `on_opened` / `on_closed`，交互不依赖动画结束 | `TeachingTip.cpp` 在 `OnIsOpenChanged` 与 `ClosePopupWithAnimationIfAvailable` 检查 `SharedHelpers::IsAnimationsEnabled()`，关闭动画时直接 idle / `ClosePopup()`；本库按主题 `reduced_motion()` 在首帧与关闭路径直接落终态并立即回调。探针 `reduced-motion`：打开首帧 50.7 ms 即完整包围盒，关闭首帧仍完整、55.3 ms 已卸载。 |
| 页脚/标题按钮与挡板状态 | 背景、描边、前景颜色离散切换（页脚静止透明/三级底色，悬停 `subtle_fill_hover`，按下 `subtle_fill_pressed`；标题关闭的 32×32 可见按钮静止透明，悬停/按下填充与描边，高对比度用 `ButtonFace` / `HighlightText` / `Highlight`） | 0 ms | 无动画；减少动效相同 | 模板 `AlternateCloseButton` / `DefaultButtonStyle` 的 `VisualState` 离散设置；无窗口单测核对标题关闭内外层尺寸与各状态色，非交互探针只核对静态颜色与命中，不记作过渡。 |

### 实现要点与容差

- **独立完成任务的归属**。展开/收起的完成回调由 `spawn_detached` 在 `Owner::detached()` 下 `spawn`：放置 effect 在首次测量从 0 稳定到内容高度时会再次运行，若完成任务挂在 effect 自身 owner 下会被 cleanup 取消，导致 `on_opened` 不触发、关闭后不卸载。每个任务同时检查 `alive`（组件卸载时置 false）与 `generation` 代号，旧任务不写信号、不回调。
- **关闭后重置测量**。卸载时把 `tip_size`、`hero_height`、`nonhero_height` 清 0；再次打开先等待新子树完成测量再放置、启动动画和聚焦，避免沿用上一次尺寸或对已卸载的页脚按钮调用 `focus()`（重新打开后的轻关闭焦点由探针覆盖）。
- **首帧隐藏与定位**。外层包装在 `positioned` 为真前 `opacity: 0`、为真后离散变 1；定位、轴心、尾巴方向、Hero 方向和尺寸均由 `watch_measure` 测量后在同一放置 effect 中更新。展开/收起只作用于内层 `ScaleX`/`ScaleY`，不改变布局盒。
- **探针测量与容差**。探针只用 `PostMessageW`、`PrintWindow` 与交互间的 UIA，不移动鼠标、不激活窗口。动画以点击前 `perf_counter` 为时间零点，`PrintWindow` 每帧约 30–50 ms，帧时间记录在抓帧开始前，因此拟合出的启动偏移包含输入处理与首帧调度延迟，不代表官方延迟；对示例 1 的缩放测量用基线差分框的顶边与右边（遮掉 y ≥ 180 DIP 的状态文字行），以 `(内容根左缘, 目标中心 y)` 为轴心、稳定帧包围盒为满幅，分别求 X/Y 比例；按官方曲线对 300 ms 展开 / 200 ms 收起做 0.5 ms 步长启动偏移搜索，要求 RMS ≤ 0.06（最终复验 0.0413 / 0.0045）、至少 3–4 帧落在曲线区间、方向单调、至少 3 个中间比例、展开首帧 ≤ 0.6 且终帧 1.0、收起末帧保持 Y 比例大于 X 比例且小于 0.8；收起末态若采到 X ≤ 0.2 的帧，则断言 X 接近 `20/336 = 0.0595`（±0.10）、Y 接近 `20/81.33 = 0.2459`（±0.12）。
- **无淡入检查**。对展开中比例 ≥ 0.15 与收起中 ≥ 0.3 的可见帧，按实时比例映射到内容根 `(0.75w, 0.8h)` 的背景点取 3×3 中位数，要求与主题三级底色相差 ≤ 3；若存在透明度淡入，该点会向页面底色混合并被断言发现。

## 已知限制与偏差

- **未实现属性/接口**：没有 `TitleTemplate`、`SubtitleTemplate`、`IconSource` 的位图/字体/路径源类型（仅 Fluent 图标目录名）、`ActionButtonCommand` / `CloseButtonCommand` / `CloseButtonStyle` / `ActionButtonStyle`、`Closing`/`Closed` 的 deferral 或 `TeachingTipAutomationPeer` 的窗口开闭通知；没有 F6 焦点循环与关闭后回焦先前元素。`Target` 仅支持同窗口 `ElementRef`，不支持任意 `FrameworkElement` 或跨窗口目标。
- **窗口模型**：提示渲染在宿主窗口 overlay 内，不是官方独立 `Popup` 窗口；因此不会越过宿主窗口边界，`ShouldConstrainToRootBounds=false` 也只相对宿主内容区定位，不创建独立弹窗。轻关闭挡板覆盖宿主窗口客户区。
- **外观近似**：轻关闭背景用 [In-app Acrylic](../../src/material.rs) 叠加纹理近似官方 `TeachingTipTransientBackground`，系统关闭透明效果时退回 `ACRYLIC_FALLBACK` 实色；阴影用主题 32 DIP 近似，不含系统噪声，且是静态阴影、不随官方 `Translation.Z` 动画插值高度。高对比度预览禁用 Acrylic 与阴影。内容根与尾巴描边统一使用官方 `SurfaceStrokeColorDefault`（`#66757575`，高对比度窗口文字色），四边 1 DIP 圆角描边，与模板快照 `144a053` 的 `TeachingTipBorderBrush` / `TeachingTipContentBorderThicknessUntargeted=1,1,1,1` 一致；官方 `m_tailEdgeBorder` 仅在本库模板快照未定义的模板变体中出现，本库没有对应层。
- **无目标尾巴**：无目标且 `TailVisibility=Auto` 时不渲染尾巴；`Visible` 会按实际放置模式显示尾巴，但 `Auto` 无目标时回退到 `Bottom` 的尾巴方向，未单独复验该组合在真实窗口中的像素。
- **平台与输入**：仅在 Windows 11 x64、150% DPI、亮/暗/高对比度预览/强制减少动效下运行真实窗口探针；未验证其它 DPI、多显示器/负坐标、真实系统高对比度或减少动效开关、触摸、IME、屏幕阅读器完整朗读、macOS 与窄窗口长文本滚动。RTL 仅按 `layout_rtl()` 镜像放置逻辑，未在真实 RTL 系统验证。NSH 的 `TrackMouseEvent` 在合成鼠标消息下会立即产生离开事件，非交互探针不抓取标题关闭按钮的真实悬停/按下截图；32×32 内缩按钮与状态色由无窗口单测覆盖。
- **与官方默认值差异**：`PlacementMargin` 默认四边 0、`ShouldConstrainToRootBounds` 默认 `true`、`IsLightDismissEnabled` 默认 `false`、`TailVisibility` 默认 `Auto`，均与 WinUI 一致；未发现公开默认值偏差。

## 样张

```sh
cargo run --locked -p fluent-nsh-showcase --bin teaching_tip
```

独立样张复刻 WinUI Gallery 的三个 `TeachingTip` 示例：示例 1 带目标（右侧放置）、标题/副标题、`arrow_sync` 图标与标题关闭按钮；示例 2 无目标、轻关闭、Action button / Close button 页脚与 20 DIP 外边距，首选 `Auto`；示例 3 带目标、首选 `Bottom`、180 DIP 高的 Sunset Hero 图与正文 `Description can go here`，因目标靠近窗口底部按官方回退落到 `TopRight`。每个示例下方输出 `Open / Opened / Closed`（示例 2 另有 `Action clicks`）状态文字。样张窗口 720×560，支持 `--light`、`--dark`、`--high-contrast-preview`、`--reduced-motion`。测试只使用独立样张，不构建、不启动旧 Gallery。

## 验证

- Rust 无窗口单测 `cargo test --locked -p fluent-nsh --lib teaching_tip::tests::` 共 20 项：默认值、动画常量与曲线、轴心表、尾巴框与 SVG、尾巴可见性、目标/无目标定位、可用性与回退顺序、RTL、Hero 方向、约束与放置不下、受控打开/关闭、Action/Close/标题关闭、`Closing` 取消、轻关闭 Escape 与原因、放置不下回调顺序、带目标提示只触发一次 `Opened`、标题关闭外层 40×40 / 内层 32×32 与 WinUI 状态色及键盘焦点环、高对比度按下描边、`SurfaceStrokeColorDefault` 描边、目标移动/窗口缩小后缓存方向重验与关闭。
- 样张单测 `cargo test --locked -p fluent-nsh-showcase --bin teaching_tip` 1 项：挂载三个示例、打开示例 1 并点击标题关闭、打开示例 2 点击 Action 保持打开并点击 Close 关闭、打开示例 3 显示 Hero 与正文。
- Windows 非交互探针（只用 `PostMessageW`、UIA 与 `PrintWindow`，不移动真实鼠标、不激活窗口）：

```sh
python scripts/windows/smoke_teaching_tip.py \
  --exe target/debug/teaching_tip.exe \
  --out target/teaching_tip-smoke
```

四个用例：`light`（示例 1 展开/收起轨迹与无淡入、几何、尾巴/描边/阴影/底色、标题关闭；示例 2 无目标几何、无尾巴、轻关闭 Acrylic、焦点、Action 不关闭、Close 按钮、Escape、外部挡板、展开途中关闭；示例 3 TopRight 回退、Hero 像素、正文、标题关闭；示例 1 收起途中重开）、`dark`、`high-contrast-preview`、`reduced-motion`。描边按 `SurfaceStrokeColorDefault` 合成值逐行核对（亮色 196、暗色 71、高对比度 255）。轨迹、截图与 `summary.json` 保存在 `target/teaching_tip-smoke/<case>/`（本地产物，不入库）。
