# SplitView

[Learn](https://learn.microsoft.com/windows/apps/design/controls/splitview) · [SplitView.xaml](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/SplitView/SplitView.xaml) · [SplitView_themeresources.xaml](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/SplitView/SplitView_themeresources.xaml) · [SplitView.cpp](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/SplitView/SplitView.cpp) · [SplitView_Partial.cpp](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/SplitView/SplitView_Partial.cpp)

`fluent_split_view` 是 WinUI `SplitView` 的受控实现：一个贴在左或右边缘的面板，带四种 `DisplayMode`、48 DIP 紧凑栏、Overlay / CompactOverlay 的轻关闭与 `PaneOpening` / `PaneOpened` / `PaneClosing` / `PaneClosed` 事件。模板、主题令牌、状态 Setter 与全部 `DisplayModeStates` 故事板来自固定提交 `144a053` 的 `SplitView.xaml` / `SplitView_themeresources.xaml`；事件顺序、焦点移动、轻关闭路径与尺寸变化关闭来自 `SplitView.cpp` / `SplitView_Partial.cpp`。

源码在 [`src/controls/split_view.rs`](../../src/controls/split_view.rs)，单测在 [`src/controls/split_view/tests.rs`](../../src/controls/split_view/tests.rs)，独立样张在 [`showcase/src/bin/split_view.rs`](../../showcase/src/bin/split_view.rs)，原生探针在 [`scripts/windows/smoke_split_view.py`](../../scripts/windows/smoke_split_view.py) 与[反例测试](../../scripts/windows/test_smoke_split_view.py)。实测记录见 [Windows 验证记录](../validation-windows.md)。

## 上游出处

| 项 | 依据 |
| --- | --- |
| 默认值：`OpenPaneLength=320`、`CompactPaneLength=48`、`PaneBackground=SystemControlPageBackgroundChromeLowBrush`、`BorderBrush=SystemControlForegroundTransparentBrush`、`BorderThickness=SplitViewLeftBorderThemeThickness`（`0,0,1,0`）、`CornerRadius=0`、150 ms `BackgroundTransition` | 主题资源与 `DefaultSplitViewStyle`；`SplitView_themeresources.xaml` |
| 模板结构：`PaneRoot`（`PaneTransform`、裁剪 `PaneClipRectangle` + `PaneClipRectangleTransform`）、`HCPaneBorder`、`ContentRoot`（`ContentTransform`）、`LightDismissLayer` | 模板；`SplitView.xaml` |
| `DisplayModeStates` 状态：`Closed`、`ClosedCompactLeft/Right`、`OpenOverlayLeft/Right`、`OpenCompactOverlayLeft/Right`、`OpenInlineLeft/Right` 与 16 个 `VisualTransition` 故事板 | 模板；`SplitView.xaml` |
| `OverlayVisibilityStates`：`LightDismissOverlayMode=On` 时才给轻关闭层填 `SplitViewLightDismissOverlayBackground`（浅色 `#99FFFFFF`、深色 `#99000000`、高对比度窗口色 60%） | 模板；`SplitView.xaml` |
| `IsLightDismissible`（Overlay / CompactOverlay）、`PaneClosing` 只对轻关闭可取消、Escape、尺寸变化关闭、焦点进出面板、`OpenPaneLength="Auto"` 按面板测量宽度 | 代码；`SplitView.cpp`、`SplitView_Partial.cpp` |

## 入口与参数

### `fluent_split_view`

```rust
fluent_split_view(
    is_pane_open: impl Into<Prop<bool>>,
    settings: SplitViewSettings,
    change: impl Fn(bool) + 'static,
    pane: impl IntoElement,
    content: impl IntoElement,
) -> View
```

### `fluent_split_view_with_events`

```rust
fluent_split_view_with_events(
    is_pane_open: impl Into<Prop<bool>>,
    settings: SplitViewSettings,
    change: impl Fn(bool) + 'static,
    events: SplitViewEvents,
    pane: impl IntoElement,
    content: impl IntoElement,
) -> View
```

`is_pane_open` 是唯一真相；轻关闭（遮罩按压、Escape、尺寸变化）通过 `change(false)` 提案关闭，调用方修改 `is_pane_open` 才真正开合。`pane` 与 `content` 关闭时保持挂载，内部状态不丢失。`change` 只在轻关闭路径被调用；事件里的 `PaneClosing` 返回 `true` 可取消轻关闭。

### `SplitViewSettings`

| 字段 | 类型 / 默认值 | 对应 WinUI 属性与说明 |
| --- | --- | --- |
| `display_mode` | `Prop<SplitViewDisplayMode>`，`Overlay` | `DisplayMode`。见下方模式表。 |
| `pane_placement` | `Prop<SplitViewPanePlacement>`，`Left` | `PanePlacement`：`Left` / `Right`。 |
| `open_pane_length` | `Prop<f32>`，`320.0` | `OpenPaneLength`（DIP）。`NaN` 等价 `Auto`（见 `.auto_open_pane_length()`）；非正或非有限值按 0。 |
| `compact_pane_length` | `Prop<f32>`，`48.0` | `CompactPaneLength`（DIP），夹取到 `open_pane_length`。 |
| `pane_background` | `Prop<Option<AdaptiveColor>>`，`None` | `PaneBackground`。`None` 用 `SystemControlPageBackgroundChromeLowBrush`：浅 `#F2F2F2`、深 `#171717`、高对比度窗口色。 |
| `border_brush` | `Prop<Option<AdaptiveColor>>`，`None` | `BorderBrush`。`None` 用 `SystemControlForegroundTransparentBrush`：普通主题透明，高对比度窗口文字色。 |
| `border_thickness` | `Prop<Edges<f32>>`，`[0, 1, 0, 0]`（上右下左） | `BorderThickness`。默认 `SplitViewLeftBorderThemeThickness`，即内侧边 1 DIP；`Right` 放置时 `HCPaneBorder` 自动移到面板左缘，调用方给的自定义边按原样应用。 |
| `corner_radius` | `Prop<Corners<f32>>`，全 0 | `CornerRadius`（`SplitViewPaneRootCornerRadius`）。 |
| `light_dismiss_overlay` | `Prop<LightDismissOverlayMode>`，`Auto` | `LightDismissOverlayMode`，复用 [Popup](popup.md#遮罩与轻关闭) 的枚举。`Auto` 与 `Off` 桌面都不画遮罩；`On` 绘制主题遮罩。 |
| `focus_return` | `Prop<Option<ElementRef>>`，`None` | NSH 扩展：可轻关闭面板关闭后焦点返回的元素。WinUI 恢复打开前的焦点元素；NSH 无法查询该元素，在样张里显式指向 `IsPaneOpen` 按钮。未设置时焦点离开面板。 |
| `pane_background_transition` | `Prop<Option<BrushTransition>>`，`Some(150 ms 线性)` | 模板 `PaneRoot` 的 `BackgroundTransition`；`None` 即时切换。 |

链式构造器：`.display_mode(...)`、`.pane_placement(...)`、`.open_pane_length(...)`、`.auto_open_pane_length()`、`.compact_pane_length(...)`、`.pane_background(...)`、`.border_brush(...)`、`.border_thickness(...)`、`.border_thickness_all(...)`、`.corner_radius(...)`、`.corner_radius_all(...)`、`.light_dismiss_overlay(...)`、`.focus_return(...)`、`.pane_background_transition(...)`。

### `SplitViewEvents`

`.on_pane_opening(Fn())`、`.on_pane_opened(Fn())`、`.on_pane_closing(Fn() -> bool)`、`.on_pane_closed(Fn())`。顺序与 WinUI 相同：打开先 `PaneOpening` 再 `PaneOpened`，关闭先 `PaneClosing` 再 `PaneClosed`；与 WinUI 一样，`Opened` / `Closed` 在新故事板刚开始时就触发，而不是动画结束。`PaneClosing` 的返回值只在轻关闭路径生效（遮罩、Escape、尺寸变化）；调用方直接改 `is_pane_open` 关闭时仍会调用 `PaneClosing`，但忽略返回值。

### 模式与放置

| `SplitViewDisplayMode` | 关闭时 | 打开时 | 可轻关闭 |
| --- | --- | --- | --- |
| `Overlay`（默认） | 面板隐藏，内容占满 | 面板覆盖内容，内容不动 | 是 |
| `Inline` | 面板隐藏，内容占满 | 面板推开内容，内容让出面板宽度 | 否 |
| `CompactOverlay` | 48 DIP 栏可见，内容在栏后 | 面板从栏展开覆盖内容，内容不动 | 是 |
| `CompactInline` | 48 DIP 栏可见，内容在栏后 | 面板从栏展开并把内容推到面板边缘 | 否 |

## 样式与几何

| 项 | 值 | 依据 |
| --- | --- | --- |
| 展开宽度 / 紧凑宽度 | 默认 320 / 48 DIP；`Auto` 取面板根自然宽度（包括描边） | `SplitViewOpenPaneThemeLength`、`SplitViewCompactPaneThemeLength`；`OpenPaneLength="Auto"` 测量 `Pane`。 |
| 面板背景 | 浅 `(242, 242, 242)` / 深 `(23, 23, 23)` / 高对比度窗口色 `(0, 0, 0)` | `SystemControlPageBackgroundChromeLowBrush`；探针 `light` / `dark` / `high-contrast-preview` 实测。 |
| 描边 | 面板根 `BorderBrush` + `BorderThickness`（默认内侧边 1 DIP）+ 高对比度 `HCPaneBorder` 1 DIP 窗口文字色；普通主题两者都透明 | `HCPaneBorder` 是 `Width=1` 的矩形，`Fill=SystemControlForegroundTransparentBrush`；高对比度预览下探针实测 254.5 / 255.5 DIP 为白色描边、253.5 DIP 为面板色、256.5 DIP 为内容色，关闭后描边消失。 |
| 圆角 | 默认 0 | `SplitViewPaneRootCornerRadius`。 |
| 遮罩 | `LightDismissOverlayMode=On`：浅色 `#99FFFFFF`（白 60%）、深色 `#99000000`（黑 60%）、高对比度窗口色 60%；叠在内容上，浅色合成 `(226, 237, 250)`、深色 `(6, 17, 27)` | `SplitViewLightDismissOverlayBackground`；当前 Gallery 样张只使用默认 `Auto`，探针验证不绘制遮罩但轻关闭层仍拦截按压，`On` 的遮罩颜色由单测覆盖。 |
| 背景过渡 | 模板默认 150 ms 线性 RGB；减少动效即时 | `BrushTransition`；复用 [Border 动效](border.md#动效) 的笔刷规则。 |

## 状态矩阵

| 状态 | 面板 | 内容 | 轻关闭层（遮罩） | 命中与焦点 | 事件 |
| --- | --- | --- | --- | --- | --- |
| 关闭（`Overlay` / `Inline`） | 隐藏，不参与命中与 UIA | 占满分栏 | 不存在（不拦截） | 焦点在内容控件 | — |
| 关闭（`CompactOverlay` / `CompactInline`） | 48 DIP 栏可见、可命中，面板根可聚焦 | 从栏右侧开始 | 不存在 | 焦点在内容控件 | — |
| 打开（`Overlay` / `CompactOverlay`） | 覆盖内容，位移/裁剪按故事板 | 保持位置 | 可见且拦截面板外按压；`On` 才绘制颜色；淡出中仍拦截 | 打开后焦点移到面板根；Escape / 遮罩按压 / 尺寸变化请求 `change(false)`，关闭后焦点返回 `focus_return` | `opening` → `opened`；轻关闭 `closing` → `closed`；`closing` 可被 `PaneClosing` 取消 |
| 打开（`Inline` / `CompactInline`） | 占据分栏，推开内容 | 为面板让出宽度 | 不拦截 | 焦点不移动；Escape、内容区按压都不关闭 | `opening` → `opened`；应用改 `is_pane_open` 时 `closing`（忽略返回值）→ `closed` |
| 关闭动画中 | 按关闭故事板退场；`closing` 期间高对比度描边保持可见 | 按故事板回位 | 保持拦截直到结束 | 焦点已返回 | `closing` → `closed` 已触发 |
| 打开/关闭途中切换 `is_pane_open` 或模式 | 新故事板从起态重新开始（打开故事板从固定起始帧；关闭从当前 live 帧） | 同步 | 随模式更新 | 同上 | 新请求各自触发对应事件 |
| 减少动效 | 直接落到终态 | 同左 | 按终态 | 同上 | 事件仍触发，不排帧 |

轻关闭的三条路径一致：按下遮罩、在根节点按下 Escape（不重复、且不是被下层消费的默认事件）、根节点尺寸变化（忽略首次布局）。三者都先调用 `PaneClosing`，返回 `true` 则保持打开；通过后设置 `dismissing` 防止重复请求，并调用 `change(false)`。应用通过 UIA `Invoke` 或直接改信号关闭不走 `request_dismiss`，因此不受 veto 影响；`PaneClosing` 返回值只对轻关闭路径生效（单测覆盖）。Escape 在可轻关闭的面板之间是「已处理」语义的：NSH 把同一按键沿焦点路径发给每个祖先视图（`Core::key_path`），因此最内层可轻关闭且打开的面板在尝试关闭前先认领该次按键（对应 `CSplitView::OnKeyDown` 先置 `m_bHandled` 再 `TryCloseLightDismissiblePane`），外层 SplitView 看到同一 `KeyEvent` 的认领后不再关闭自己的面板；`PaneClosing` 取消关闭仍保持认领，不可轻关闭或已关闭的内层不认领，认领在本次回合的提交轮（`after_render`）结束时清除，同一回合内内层再次收到同一按键时若已不能轻关闭会主动释放认领。

## 动效

### 故事板拆解

WinUI 动画模板的三条空间通道与遮罩不透明度：`PaneTransform.TranslateX`、`PaneClipRectangleTransform.TranslateX`（裁剪面板）、`ContentTransform.TranslateX` 与 `LightDismissLayer.Opacity`。本库每帧把它们换算为屏幕空间量：内容让出的空间 `space`（立即切到新状态，对应模板的 `ColumnDefinition` Setter）、内容位移 `content_dx`、面板位移 `pane_x`、面板从外缘起还可见的宽度 `visible`（裁剪）与遮罩不透明度 `scrim`。`O` 为打开长度，`C` 为紧凑长度，`dir` 为 `-1`（左）或 `+1`（右）。

| 触发 / 起态 → 终态 | 层与属性、起止值、轴心或裁剪 | 延迟、时长、曲线 / 关键帧 | 中断策略、减少动效终态 | 上游依据、实现差异、观测量 |
| --- | --- | --- | --- | --- |
| `Closed` → `OpenOverlayLeft/Right` | 面板立即 `Visible`；`PaneTransform` `dir·O` → 0；裁剪平移 `dir·O` → 0；`LightDismissLayer` 立即 `Visible`，不透明度 0 → 1；内容不动 | 350 ms，`cubic-bezier(0.1,0.9,0.2,1.0)`（`KeyTime="0:0:0.35"`）；无延迟 | 打开中途关闭时新关闭从 live 帧接续；打开中途重开从固定起态重播；减少动效直接终态 | 模板 `Closed` → `OpenOverlayLeft` / `OpenOverlayRight`。实测 `light` 屏幕左缘 0→256 DIP：350 ms 曲线误差 0.019（延迟 44 ms，拟合时长 366 ms，39 帧）；`dark` 误差 0.026；`high-contrast-preview` 误差 0.018；`CompactOverlay` 48→256 误差 0.006（350 ms，38 帧）；`Right` 从右缘 0→256 误差 0.009（346 ms，39 帧）；`Length 320` 0→320 误差 0.006（346 ms，39 帧）。 |
| `OpenOverlayLeft/Right` → `Closed` | 面板与裁剪平移 0 → `dir·O`（自 live 值）；遮罩不透明度 1 → 0；面板到结束时折叠；内容不动 | 120 ms，同曲线（`KeyTime="0:0:0.12"`）；遮罩从 1 开始 | 关闭中途重开从固定起态；关闭中途再关闭从 live 接续；减少动效直接终态 | 模板 `OpenOverlay*` → `Closed`。实测 `light` 遮罩按压关闭 256→0 误差 0.036（延迟 18 ms，拟合 108 ms，22 帧）；Escape 关闭误差 0.031（拟合 112 ms）；`CompactOverlay` 256→48 误差 0.012（124 ms）；`Right` 256→0 误差 0.041（128 ms）；`Length 320` 320→0 误差 0.032（132 ms）；`dark` 误差 0.019（124 ms）；`high-contrast-preview` 误差 0.008（116 ms）。 |
| `Closed` → `OpenInlineLeft/Right` | `ContentRoot` 立即切到列 1；`PaneTransform` `dir·O` → 0；裁剪平移 `dir·O` → 0；`ContentTransform` 从 `dir·O` → 0（`SplitViewPaneAnimationOpenPreDuration` 0.19999 s）；屏幕上内容左缘 0→O，面板从边缘滑入并露出两者之间的空白 | 200 ms，`cubic-bezier(0.0,0.35,0.15,1.0)`（`SplitViewPaneAnimationOpenDuration`） | 同 Overlay；减少动效直接终态 | 模板 `Closed` → `OpenInlineLeft` / `OpenInlineRight`。实测 `light` 内容左缘 0→256 误差 0.014（延迟 88 ms，拟合 196 ms，23 帧）；`CompactInline` 栏 48→256 误差 0.012（196 ms，26 帧）；`Right` `CompactInline` 48→256 误差 0.015（220 ms，25 帧）；`Right` `Inline` 0→256 误差 0.066（228 ms，27 帧）；间隙取色始终是内容底色（见实测）。 |
| `OpenInlineLeft` → `Closed` | `ContentRoot` 立即回到 `Column=0`、`Span=2`；`ContentTransform` 离散 `+O`（右放置 `−O`）→ 0；`PaneTransform` 0 → `dir·O`（live）；可见宽度左放置 O→C（模板 `PaneClipRectangleTransform` 0 → `−(O−C)`），右放置保持 O 随面板滑出（模板 0 → `−O`）；结束时折叠面板 | 100 ms，同内联曲线（`SplitViewPaneAnimationCloseDuration`） | 同 Overlay；减少动效直接终态 | 模板 `OpenInlineLeft` / `OpenInlineRight` → `Closed`。实测 `light` 内容左缘 256→0 误差 0.008（延迟 62 ms，拟合 116 ms，17 帧）；`Right` 256→0 误差 0.011（88 ms，18 帧）。 |
| `ClosedCompactLeft` → `OpenInlineLeft` | 内容位移从 `−(O−C)` → 0；裁剪平移 `−(O−C)` → 0；内容列立即切到 1，面板从栏右缘展开 | 200 ms，内联曲线 | 同内联；减少动效直接终态 | 模板 `ClosedCompactLeft` → `OpenInlineLeft`（`ClosedCompactRight` → `OpenInlineRight` 对称）。实测 `light` 屏幕范围 48→256 误差 0.012（196 ms，26 帧）；`Right` 48→256 误差 0.015（220 ms，25 帧）。 |
| `OpenInlineLeft` → `ClosedCompactLeft` | 列 1 立即变为紧凑宽 `C`；内容位移从 `+(O−C)` → 0；裁剪平移 0 → `−(O−C)`（可见宽度 O→C）；面板保持可见；内容左缘从 O → C | 200 ms，内联曲线（`SplitViewPaneAnimationOpenDuration`） | 同内联；减少动效直接终态 | 模板 `OpenInlineLeft` → `ClosedCompactLeft` 用 `OpenDuration`。实测 `light` 256→48 误差 0.019（延迟 48 ms，拟合 208 ms，26 帧）。 |
| `OpenInlineRight` → `ClosedCompactRight` | 列 1 立即变为 `C`；裁剪平移 0 → `+(O−C)`（面板从右缘收起）；面板右对齐 | **100 ms**，内联曲线（`SplitViewPaneAnimationCloseDuration`）——官方模板左右不对称 | 同内联；减少动效直接终态 | 模板 `OpenInlineRight` → `ClosedCompactRight` 使用 `CloseDuration`。实测 `light` 右缘 256→48 误差 0.026（延迟 56 ms，拟合 104 ms，17 帧）。 |
| `OpenCompactOverlayLeft/Right` ↔ `ClosedCompact*` | 栏立即出现/保持；裁剪平移：关闭时 `0` → `−(O−C)`（左）/ `+(O−C)`（右），打开时从该值 → 0；遮罩 1 → 0 / 0 → 1；内容不动 | 打开 350 ms、关闭 120 ms，Overlay 曲线 | 同 Overlay；减少动效直接终态 | 模板 `ClosedCompact*` ↔ `OpenCompactOverlay*`。实测 `light` 打开 48→256 误差 0.006（350 ms，38 帧）；关闭 256→48 误差 0.012（124 ms，22 帧）。 |
| 面板背景换色 | 面板根 `Background` 在 150 ms 内线性 RGB 到新值；`None` 或减少动效即时 | 150 ms 线性（`BrushTransition` 默认） | 中断从当前在屏颜色重播完整时长 | 模板 `BackgroundTransition Duration="0:0:0.15"`；本库沿用 [Border](border.md#动效) 的 `BrushTransition` 规则。探针未单独采背景过渡轨迹。 |
| 减少动效（所有方向） | 每个状态直接落到对应静止帧，无中间姿态 | 0 ms | 运行中切换减少动效立即落到对应终态 | `reduced-motion` 实测打开 0→256、关闭 256→0 都只有起止两态，共 53 帧。 |

探针从点击前的 `perf_counter` 开始连续 `PrintWindow` 取帧，记录每帧中点时间与屏幕扫描线上的面板范围；为减小取帧对 UI 线程的阻塞，动画帧只抓取窗口顶部条带（高度覆盖样张顶部与标题带）。判据分两部分（见 `scripts/windows/smoke_split_view.py` 的 `fit_tween`）：

- **固定时长的曲线误差**：按故事板时长与曲线，只搜索 0 到首帧变化时间之间的延迟，要求最大进度误差 ≤ 0.14。实测所有轨迹误差 0.006–0.066；帧间隔约 12 ms、150% DPI 取整与触发延迟（实测 14–102 ms，含一次 `next_frame` 起步）解释残差，不宣称像素级逐帧一致。内联关闭的内容位移由标题带右端墨迹位置测量，掩码用 Pillow 在 C 层生成（逐像素 Python 循环每帧约 36 ms，会阻塞 UI 线程导致漏帧）。
- **自由拟合时长**：固定曲线，在 0.6–1.45 倍时长范围内自由搜索时长与延迟，要求误差 ≤ 0.14 且拟合时长与官方时长相差不超过 `max(0.4 × 时长, 60 ms)`。100–120 ms 的关闭在当前帧间隔下自由拟合波动大（实测 88–132 ms），因此关闭主要依靠固定时长曲线判据，自由拟合只作粗界。
- 100–120 ms 的关闭要求至少 1 个中间帧，200–350 ms 的动作要求 3–4 个；反向、未回落到终态、只出现起止两态或只朝相反方向移动都会被判失败。`scripts/windows/test_smoke_split_view.py` 的 30 项反例覆盖这些判据，包括更长时间/更慢关闭、错误曲线、抖动噪声与减少动效中间帧。

### 中断与减少动效

- 打开故事板从模板固定起始帧开始；关闭故事板从 live 帧继续，因此打开途中关闭从当前姿态接续，关闭途中重开从打开故事的固定起态重新开始。旧异步任务由 `generation` 保护，不会覆盖新状态。
- `animations` 关闭或减少动效时，`Motion::snap` 取消任务直接落到对应静止帧；Template 仍按「打开可见、关闭末帧折叠」更新可见性与命中。
- 关闭动画中轻关闭层继续拦截按压（`scrim_live_at_end` 为假时在结束时移除），与模板把 `LightDismissLayer` 的可见性放到关闭故事板结束时一致。

## 键盘、焦点与辅助技术

- 打开 `Overlay` / `CompactOverlay` 时，面板根在下一渲染帧后取得焦点（`after_render(pane_ref.focus())`）；关闭（Escape、遮罩按压、尺寸变化，或应用改 `is_pane_open`）时若焦点由打开取得，则返回 `focus_return` 指定的元素，没有指定则面板失焦。`focus_return` 是 NSH 扩展，因为 NSH 不能查询 WinUI 的「打开前焦点元素」。探针验证关闭后 `IsPaneOpen` 按钮的 `HasKeyboardFocus` 为真。
- 面板关闭隐藏（`Overlay` / `Inline`）时对辅助技术与命中隐藏（`accessibility_elements_hidden` / `invisible`），不可聚焦；面板根仅在可轻关闭且打开且显示时可聚焦。面板内的按钮与文字保持调用方提供的 UIA 角色和名称（探针读取 `People` / `Globe` / `Message` / `Mail` 导航按钮并在 `Inline` / `CompactInline` / `Overlay` 打开时点击它们）。
- Escape 只在模式可轻关闭且打开时由根节点捕获（`capture_keys`），按下且未被更深的输入消费时触发轻关闭；重复按键不重复请求。`Inline` / `CompactInline` 的 Escape 与内容区按压不关闭面板，探针已断言。
- 嵌套 SplitView 按一次 Escape 只关闭最内层可轻关闭的面板：内层根节点先于外层收到同一按键（NSH 的 `key_path` 从焦点视图向上），内层认领后外层不再处理；内层关闭、`PaneClosing` 取消、内层处于 Inline 或已关闭、以及随后同回合或下一回合的第二次 Escape 分别由单测覆盖（`nested_*`、`closed_inner_*`、`non_dismissible_inner_*`、`vetoed_inner_*`）。
- 轻关闭层是 `focusable(false)`、`accessibility_elements_hidden(true)` 的透明层，不进入 Tab 顺序，也不重复暴露到 UIA。
- 高对比度下描边 `HCPaneBorder` 只作为绘制元素，对辅助技术隐藏。

## 已知限制与偏差

- **焦点**：WinUI 打开时把焦点移到面板内首个可聚焦元素，关闭时恢复到打开前的焦点；NSH 没有「首个可聚焦后代」查询，面板根自身作为焦点停靠点，可能聚焦到面板容器而不是第一个内部控件。`focus_return` 需调用方显式提供。
- **键盘**：没有 Tab 循环陷阱、手柄方向键焦点导航、SplitView 边界外的外层轻关闭层，也没有返回键集成；仅遮罩按压、Escape 与尺寸变化三条轻关闭路径。NSH 不提供停止冒泡的接口，嵌套 Escape 的已处理认领按 `key_path` 顺序在同一回合内生效；同一提交轮结束前若把内容完全相同的 `KeyEvent` 只派发给外层（绕过引擎真实派发或焦点已离开内层子树），会被当作同一次按键，真实平台的不同按键事件带各自时间戳故不会碰撞。
- **遮罩**：`LightDismissOverlayMode=Auto` 在桌面等同 `Off`（没有 Xbox 检测）；`On` 只是视觉遮罩，命中层在可轻关闭且打开时始终存在。高对比度遮罩用主题窗口色 60% 近似系统窗口色，未在真实系统高对比度主题下逐像素核对。
- **Auto 长度**：`OpenPaneLength="Auto"` 使用面板根的自然宽度（含描边）；WinUI 测量的是 `Pane` 元素本身（`m_paneMeasuredLength`），两者在 `Pane` 没有外边距/外部边框时一致。Auto 长度由单测覆盖；当前 Gallery 样张未提供 Auto 选项。
- **描边**：默认 `BorderThickness` 固定为 `SplitViewLeftBorderThemeThickness`（内侧边 1 DIP）；`Right` 放置时 `HCPaneBorder` 移到面板左缘，但调用方显式设置的 `border_thickness` 不会自动镜像，左放置的默认值在右放置下面是面板右边（窗口边）。普通主题默认画笔透明所以默认外观无差异；高对比度 `HCPaneBorder` 已在两侧验证。
- **模板结构**：以每帧计算屏幕空间通道替代 XAML 的 `CompositeTransform` / `RectangleGeometry` 与网格列；模板的 `ColumnDefinition` 立即切换在本库是 `content_area` 在面板侧的内边距立即切换。过渡位移只影响绘制通道；命中始终按最终已布局的面板根。
- **模式切换**：打开状态下切换 `DisplayMode` 或 `PanePlacement` 按新状态的静止帧重排（如有正在运行的动画由新故事板接管）；WinUI 在这些属性变化时也会重新进入视觉状态，但本库没有逐帧对照「打开中切换模式」的原生 WinUI 视频。
- **平台未验证**：只在 Windows 11 x64 26300、150% DPI、NSH 0.12.0、rustc 1.98.0、Python 3.14.7 / Pillow 13.0.0 实测 `light`、`dark`、`high-contrast-preview`、`reduced-motion`；未验证真实系统高对比度/减少动效开关、其他 DPI、macOS、屏幕阅读器完整朗读、IME、触摸、RTL 样张与多显示器。
- **验证范围**：按用户要求只编译并验证当前 `split_view` 样张与 `fluent-nsh` 的 SplitView 单测；未运行 `--workspace` 构建/测试、其他 Showcase 二进制、`cargo doc` 或 `cargo deny`。

## 样张

```sh
cargo run --locked -p fluent-nsh-showcase --bin split_view
```

样张复刻 WinUI Gallery 的 SplitView 示例页（对照 Gallery `SplitViewPage.xaml` 与 `ControlExample.xaml`）：窗口 736×392 DIP，左侧 484×300 DIP 样张区使用 `CompactInline`、左放置、关闭状态，含 48 DIP 紧凑栏与 `People` / `Globe` / `Message` / `Mail` 四个导航项、`PANE CONTENT` 与 `SPLITVIEW CONTENT` 标题及页面文字；导航图标取自本库官方开源的 Fluent System Icons（MIT，固定上游提交见 `assets/fluent-icons.LICENSE`，经 `fluent_nsh::icons::icon_variant` 的 Regular 变体渲染），不手绘 SVG。右侧 228 DIP 选项卡片（浅 `#FBFBFB` / 深 `#2B2B2B`，左侧 `#E5E5E5` 分隔线）依次为 `IsPaneOpen` 切换按钮、`Placement` 开关（Off=Left / On=Right）、`DisplayMode` 下拉（Inline / CompactInline / Overlay / CompactOverlay）、`PaneBackground` 下拉（默认 `SystemControlBackgroundChromeMediumLowBrush`、Red、Blue、Green）、`OpenPaneLength` 滑块（128–500，步进 8，默认 256）与 `CompactPaneLength` 滑块（24–128，步进 8，默认 48）；`focus_return` 指向 `IsPaneOpen` 按钮。卡片宽度 196 DIP 的控件依赖 ComboBox 触发器对长标题做单行省略。

样张支持 `--light`、`--dark`、`--high-contrast-preview`、`--reduced-motion` 与 `--headless`（不显示窗口跑无窗口单测）。测试探针参数：`python scripts/windows/smoke_split_view.py --exe target/debug/split_view.exe --out target/split-view-smoke` 运行 `light`、`dark`、`high-contrast-preview`、`reduced-motion` 四个用例；`--case light` 只跑单例。探针在隐藏桌面与 `--headless` 下通过 `PostMessageW` 点击按钮、用 UIA 焦点加方向键 / Home / Enter 选择 ComboBox 项与调节滑块，不占用真实鼠标或窗口。
