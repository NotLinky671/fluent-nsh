# WinUI 样式规范

这份文档是 Fluent NSH 的 Windows 样式对照基准，供组件库、独立样张和样式审核共同使用。尺寸以 DIP（WinUI 文档中的 epx）为单位。设计指南给出通用层级，控件默认值和交互状态以对应 WinUI 模板为准，WinUI Gallery 展示具体页面的编排。调整已公开的默认值时，按工程规范核对调用方和兼容性。[工程规范](code-standards.md)

## 上游依据

- **Fundamentals** 的 Resources、Styles、Binding 和 Templates 展示了 WinUI 如何组织设计参数。主题相关的值通过语义资源随主题解析，同一控件的默认外观由共享样式和模板提供。[Gallery 导航目录](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/MainWindow.xaml#L187-L318) · [Resources 示例](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/XamlResources/XamlResourcesPage.xaml#L105-L159)
- **Design** 涵盖 Color、Geometry、Iconography、Spacing、Typography。**Accessibility** 涵盖屏幕阅读器、键盘和颜色对比度。示例页自己指定的值用于对应场景。[Gallery 导航目录](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/MainWindow.xaml#L235-L318)
- 文档的引用分别固定到 WinUI Gallery `6da9e3a` 和 WinUI 框架 `144a053`。两者是独立的源码参照。复查时记录实际使用的模板、资源名、主题和状态，便于定位上游变化。[Gallery 页面模板](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Pages/ItemPage.xaml) · [WinUI 通用资源](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/CommonStyles/Common_themeresources_any.xaml)

可复用的主题和控件默认样式由库提供，Showcase 负责样张布局和内容。复核颜色先找对应语义角色，复核尺寸先确认其属于控件、页面还是示例内容。[主题 API](../src/theme.rs) · [子系统导航](subsystems/README.md) · [Fluent 2 token 快照](../design/fluent-tokens.json)

## 字体与排版

WinUI 的 XAML 通用控件通过 `XamlAutoFontFamily` 在支持的语言下选择 Segoe UI Variable，并随字号应用光学尺寸。多数正文用 Regular（400），强调和标题用 Semibold（600）。下表的行高是设计指南的参考值。实现时还要核对模板的字体、实际行间距、字形回退和文字缩放，特别是中文与拉丁文字混排。[排版指南](https://learn.microsoft.com/windows/apps/design/signature-experiences/typography#type-ramp) · [Gallery Typography](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/Typography/TypographyPage.xaml#L195-L263) · [TextBlock 资源](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/CommonStyles/TextBlock_themeresources.xaml#L3-L50)

| 文本角色 | 字号／参考行高 | 字重 |
| --- | --- | --- |
| Caption | 12／16 | Regular 400 |
| Body | 14／20 | Regular 400 |
| Body Strong | 14／20 | Semibold 600 |
| Body Large | 18／24 | Regular 400 |
| Body Large Strong | 18／24 | Semibold 600 |
| Subtitle | 20／28 | Semibold 600 |
| Title | 28／36 | Semibold 600 |
| Title Large | 40／52 | Semibold 600 |
| Display | 68／92 | Semibold 600 |

## 颜色、状态与材质

WinUI 以中性的窗口底色、内容层、控件填充和描边建立层级，强调色用于主要操作和选中标记等少数位置。下表使用 XAML 的 `#AARRGGBB`，六位值为不透明的 `#RRGGBB`。写入 Rust 前按目标颜色 API 的通道顺序转换。透明色要在实际背景上合成后核验。[Gallery Color](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/Color/ColorPage.xaml#L27-L54) · [WinUI 主题资源](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/CommonStyles/Common_themeresources_any.xaml) · [XAML 主题资源指南](https://learn.microsoft.com/windows/apps/develop/platform/xaml/xaml-theme-resources)

| 语义资源 | 浅色主题 | 深色主题 |
| --- | --- | --- |
| `SolidBackgroundFillColorBase` | `#F3F3F3` | `#202020` |
| `LayerFillColorDefault` | `#80FFFFFF` | `#4C3A3A3A` |
| `CardStrokeColorDefault` | `#0F000000` | `#19000000` |
| `SurfaceStrokeColorDefault` | `#66757575` | `#66757575` |
| `SurfaceStrokeColorFlyout` | `#0F000000` | `#33000000` |
| `TextFillColorPrimary` | `#E4000000` | `#FFFFFF` |
| `TextFillColorSecondary` | `#9E000000` | `#C5FFFFFF` |
| `SubtleFillColorSecondary` | `#09000000` | `#0FFFFFFF` |
| `SubtleFillColorTertiary` | `#06000000` | `#0AFFFFFF` |
| `ControlFillColorDefault` | `#B3FFFFFF` | `#0FFFFFFF` |
| `ControlFillColorInputActive` | `#FFFFFF` | `#B31E1E1E` |
| `ControlFillColorSecondary` | `#80F9F9F9` | `#15FFFFFF` |
| `ControlFillColorTertiary` | `#4DF9F9F9` | `#08FFFFFF` |
| `ControlFillColorDisabled` | `#4DF9F9F9` | `#0BFFFFFF` |
| `AccentFillColorDefaultBrush` | `SystemAccentColorDark1` | `SystemAccentColorLight2` |
| `AccentFillColorSecondaryBrush` | 同色的 90% | 同色的 90% |
| `AccentFillColorTertiaryBrush` | 同色的 80% | 同色的 80% |
| `AccentFillColorDisabled` | `#37000000` | `#28FFFFFF` |
| `TextOnAccentFillColorPrimary` | `#FFFFFF` | `#000000` |
| `TextOnAccentFillColorSecondary` | `#B3FFFFFF` | `#80000000` |

控件填充只给不透明度，颜色本身来自按钮背后，因此悬停不是换一个色号，而是把同一层更深的半透明色叠上去。浅色页面上，标准按钮因此从 251 走到 246，强调按钮把 `#0067C0` 降到 90% 不透明度后变浅到 `(25, 117, 197)`。用不透明色模拟时，必须按按钮实际背后的底色预先合成，否则换到底材、卡片或深色页面上就会偏。[Button 状态资源](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/CommonStyles/Button_themeresources.xaml#L152-L318)

按控件模板核对默认、悬停、按压、禁用和键盘焦点。有选中或混合态时同时覆盖状态组合。强调底色和前景一起验证。以左侧 NavigationView 为例，普通悬停和选中静止用 Secondary 填充，选中悬停和未选中按压用 Tertiary，选中按压用 Secondary，按压文字用次级文本资源，选中竖条用系统强调色。高对比度使用模板对应的系统色对。[NavigationView 状态资源](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/NavigationView/NavigationView_themeresources.xaml#L5-L49)

主窗口的 Mica、Mica Alt、Desktop Acrylic 由系统处理。NavigationView 停靠时透出窗口底材，浮动时使用窗口内 Acrylic，模糊背后的应用内容。官方浮层画刷的浅色参数为着色 `#FCFCFC`、TintOpacity 0、TintLuminosityOpacity 0.85，实色回退 `#F9F9F9`。深色为 `#2C2C2C`、0.15、0.96，实色回退 `#2C2C2C`。两种透明度各自参与不同的混合。复核 NSH 的近似效果时，用相同背景比较文字边缘、控件色相和实色回退。[Acrylic 资源](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/Materials/Acrylic/AcrylicBrush_themeresources.xaml) · [Acrylic 混合实现](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/Materials/Acrylic/AcrylicBrush.cpp#L500-L548) · [Windows 系统材质](https://learn.microsoft.com/windows/apps/develop/ui/system-backdrops)

## 动效

按钮的动效只有一处：内容呈现器的 `<BrushTransition Duration="0:0:0.083" />`，填充色在 83 ms 内淡到新值。Normal、PointerOver、Pressed、Disabled 四个视觉状态本身用 `DiscreteObjectKeyFrame KeyTime="0"` 赋值，没有时长；文字在 PointerOver 不变、按下才换次级文本色。强调、弱化、重复、超链接按钮共四种模板都用同一个 83 ms，ToggleButton 的状态更多（Checked、Indeterminate 及各自的指针态）但规则相同。`BrushTransition` 只对 `SolidColorBrush` 生效，且必须是新的笔刷实例，改同一个笔刷的颜色不会触发；系统关闭动画时按瞬切处理。[按钮过渡](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/CommonStyles/Button_themeresources.xaml#L152-L318) · [隐式过渡](https://learn.microsoft.com/windows/apps/develop/motion/implicit-transitions)

按钮里的 `AnimatedIcon` 由同一组视觉状态驱动（Normal、PointerOver、Pressed），模板已接好 `AnimatedIcon.State`，禁用时回到 Normal，交给控件自己表达。系统关闭动画时显示该状态转换的最后一帧。[AnimatedIcon](https://learn.microsoft.com/windows/apps/develop/ui/controls/animated-icon)

文字在按下时从 `TextFillColorPrimary` 换成 `TextFillColorSecondary`（强调按钮从 `TextOnAccentFillColorPrimary` 换成 `…Secondary`，即 70% 白）。这是 `Foreground` 的离散赋值，不在过渡范围内：按住时文字会**一下子**变淡，松手再一下子回来，中间没有渐变。标签在 Fluent NSH 里不设自己的颜色、继承外壳的文字色，所以它跟着状态瞬切，而外壳那 83 ms 的过渡只作用于填充。

Fluent NSH 在独立背景层上做 83 ms 线性过渡。边框、文字和焦点环随状态即时更新。Subtle 的 1 DIP 边框在悬停和按下时取对应填充色。应用或系统要求减少动效时，背景也即时更新。[Button 状态说明](controls/button.md) · [WinUI 线性插值](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/components/comptree/SharedTransitionAnimations.cpp#L100-L139)

Border 没有默认模板、视觉状态或 Storyboard；只有显式设置 `BackgroundTransition` 后，`Background` 的新实色 `SolidColorBrush` 才按 `BrushTransition.Duration`（默认 150 ms）做线性 RGB 插值。`BorderBrush`、描边宽度、圆角、内边距、`BackgroundSizing` 与子元素即时更新；目标为 `null` 时立即清除，旧 `null` 到颜色淡入，过渡中再次换色从当前在屏颜色重播完整时长；系统关闭动画或减少动效时瞬切。同一笔刷实例的 `Color` 修改在 WinUI 不触发过渡，本库用 `AdaptiveColor` 值变化表示换笔刷。详见 [Border 动效](controls/border.md#动效) · [Border.cpp](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/core/core/elements/Border.cpp) · [WUCBrushManager](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/components/brushes/WUCBrushManager.cpp)

MenuFlyout 使用 250 ms、`cubic-bezier(0,0,0,1)` 的入场揭示和 83 ms 线性退场淡出。Fluent NSH 保持弹层定位不变，内部面板以实际高度的 50% 为初始偏移，连同文字滑入固定裁剪边界；退场使用 NSH Menu 的透明度过渡。未单独复现 WinUI 的独立边框缩放。详见 [DropDownButton 菜单动效](controls/drop-down-button.md#菜单动效)。

WinUI MenuFlyout 默认使用 Desktop Acrylic 系统背景。NSH 0.9 的独立弹窗不能直接模糊宿主页面，本库把 [In-app Acrylic](../src/material.rs) 放在宿主的轻关闭覆盖层，用与浮动导航相同的背景滤镜、着色和噪点近似。菜单越过宿主边界、关闭透明效果或启用高对比度时，弹窗使用整块实色。

CalendarDatePicker 的浮层使用 WinUI `PopupThemeTransition`（[FlyoutBase](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/dxaml/lib/FlyoutBase_partial.cpp)）：Bottom 起态 `y=-50` DIP、Top 起态 `y=+50` DIP，367 ms、`cubic-bezier(0.1,0.9,0.2,1.0)` 到 0；透明度 0→1 线性 83 ms、延迟 83 ms；关闭时平移保持 0，透明度线性 83 ms 到 0。字段颜色是模板 `KeyTime="0"` 的离散切换，不套用按钮的 83 ms 填充过渡。详见 [CalendarDatePicker 动效](controls/calendar-date-picker.md#动效)。

Flyout 使用同一 `PopupThemeTransition`，方向按实际放置后的主边决定：`Top` 从 `+50` DIP 向上、`Bottom` 从 `-50` DIP 向下、`Left` 从 `+50` DIP 向左、`Right` 从 `-50` DIP 向右滑入，`Full` 无位移；平移 367 ms、`cubic-bezier(0.1,0.9,0.2,1.0)`，透明度 0→1 线性 83 ms、延迟 83 ms，关闭保持位移为 0 并线性 83 ms 淡出。打开中关闭取消启动帧并把位移落到 0 后淡出，关闭中重开从实时透明度回到 1；减少动效或 `animations_enabled(false)` 直接落到终态。触发按钮沿用按钮的 83 ms 填充过渡，Flyout Presenter 自身没有状态过渡；Presenter 背景为实色 `ACRYLIC_FALLBACK` 回退。详见 [Flyout 动效](controls/flyout.md#动效)。

DatePicker 的浮层使用 WinUI `PickerFlyoutThemeTransition`（共享部件可供其他选择器复用）：不缩放内容，只裁剪浮层高度；裁剪带以字段中心（`OffsetFromCenter = fieldCenter − flyoutCenter`）为中心按 398 DIP 浮层高度缩放。本库按需求只保留打开动画：250 ms 从 50% 裁剪带扩展到完整浮层，曲线 `cubic-bezier(0,0,0,1)`；关闭删除官方 167 ms 收缩与 83 ms 淡出，直接卸载。默认位置 `OffsetFromCenter = -20.5` DIP，近边缘夹取时按实际放置位置重算。上下箭头使用本地 `caret_up` / `caret_down`（12 px Filled，16 DIP，同 CalendarView），按钮底色始终不透明 `surface`，悬停/按下叠加半透明填充；列内滚动与指针位于导航区时抑制行悬停样式。字段与按钮状态是模板 `KeyTime="0"` 的离散切换。详见 [DatePicker 动效](controls/date-picker.md#动效)。

TimePicker 复用同一 `PickerFlyoutThemeTransition` 与浮层几何，列间为 1 DIP 分隔线，12 小时制显示小时/分钟/时段三列、24 小时制隐藏时段列，列顺序按原生格式器与 RTL 规则决定；与 DatePicker 一样只保留打开动画，关闭无动画直接卸载，上下箭头同 CalendarView 的 caret SVG，导航按钮不透明底并叠加填充，步进/导航区抑制行悬停。详见 [TimePicker 动效](controls/time-picker.md#动效)。

TeachingTip 没有 XAML `Storyboard` 或 `ThemeTransition`，动效在 `TeachingTip.cpp` 的 `CreateExpandAnimation` / `CreateContractAnimation` 中用 Composition 关键帧实现：对 `TailOcclusionGrid`（模板提供时还有 `TailEdgeBorder`）围绕 `UpdateTail` 写入的 `CenterPoint` 做 `Scale` 动画。展开 300 ms、`cubic-bezier(0.1,0.9,0.2,1.0)`，从 `(min(0.01, 20/w), min(0.01, 20/h), 1)` 到 `(1, 1, 1)`；收起 200 ms、`cubic-bezier(0.7,0,1,0.5)`，从 `(1, 1, 1)` 到 `(20/w, 20/h, 1)`，不夹到 1。两条动画同时在同一个 `ScopedBatch` 中把 `ContentRootGrid` 的 `Translation.Z` 从当前值插值到 `32`（展开）或 `0.01`（收起），批次完成才触发 `Opened` 或 `ClosePopup`；系统关闭动画时（`SharedHelpers::IsAnimationsEnabled()` 为假）跳过动画直接到终态。全程不改透明度。本库保持 300/200 ms、两条曲线、轴心与起止比例，不淡出；阴影用内容根上静态 32 DIP 主题阴影近似，随包装层缩放，不单独插值 `Translation.Z`。按钮悬停/按下是离散状态切换，无 `BrushTransition`。详见 [TeachingTip 动效](controls/teaching-tip.md#动效)。

Canvas 是 `Panel` 而非 `Control`：官方没有模板、`VisualStateGroup`、`Storyboard`、`ThemeTransition` 或 Composition 动画，官方 Gallery 样例也没有过渡；`Canvas.Left` / `Canvas.Top` / `Canvas.ZIndex` 与 `Panel.Background` 的变化都即时落到新值。本库不添加动画，详见 [Canvas 动效](controls/canvas.md#动效)。

### 动效核对方法

**先按转换拆解，不按控件猜一个统一时长。** 例如 Button 的背景有过渡，前景与焦点环即时变化；CheckBox 的画入和抹除不是同一条曲线倒放。不要把这两个例子推广为其他控件的默认值。

1. 从上游模板的视觉状态和过渡追到实际绘制层，继续查隐式笔刷过渡、控件代码、Composition、AnimatedIcon 或 Lottie 资源。记录版本、固定链接、资源名及覆盖关系。模板里没有 Storyboard 不等于没有动画。原版、当前实现和拟采用的近似分别标注。
2. 在组件专题按需要填下表，每个方向、每个不同步的层单列。写清是 DIP、比例、角度、颜色还是路径进度；帧数换算用**资源自身**的帧率、区间和播放倍率，不假定显示器刷新率就是资源帧率。

| 触发 / 起态 → 终态 | 层与属性、起止值、轴心或裁剪 | 延迟、时长、曲线 / 关键帧 | 中断策略、减少动效终态 | 上游依据、实现差异、观测量 |
| --- | --- | --- | --- | --- |
| 按实际操作填写 | 区分布局、绘制与命中区域 | 瞬切也注明 | 取消、接续、反转或排队 | 指定像素区域或几何量 |

3. 对照[主题](../src/theme.rs)和 NSH 已有过渡，避免两层重复插值。先确定状态提交时机，再确定动画由谁持有、如何停止。检查挂载首帧是否误播，定位未完成时是否先画在错误位置；浮层分别观察原生窗口边界、内容、裁剪、背板与阴影。关闭时区分退场仍可见与仍拦截输入。
4. 原生采样先记录静止基线，触发前开始连续取帧，用单调时钟标记输入及各样本，按相同 DPI、外观和输入节奏重复。取色避开文字抗锯齿和圆角；位移跟踪同一图形或边界，避免把裁剪当移动。独立弹窗要用包含弹窗的合成画面。短动画不要在采帧循环中阻塞等待 UIA，另跑事件和焦点断言。
5. 分开报告输入到首次变化的延迟与实际过渡时间。比较多个中间位置及终点；回弹看峰值与回落，不套用单调断言。按实际帧间隔、像素取整和重复测量波动说明容差；采样不足不能声称曲线精确一致。对照[勾选过程采样](../scripts/windows/smoke_checkbox_specimen.py)、[菜单探针](../scripts/windows/smoke_drop_down_button.py)与[动画验收](code-standards.md#动画验收)。

## 几何、间距与图标

- 页面布局优先使用 4 DIP 网格。Gallery 的常用间距示例为 4、8、12、16、24、36、48。具体控件沿用对应模板的内边距与描边。[Gallery Spacing](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/Spacing/SpacingPage.xaml#L136-L179)
- 普通控件和行的底板使用 4 DIP 圆角，窗口、卡片和弹层通常使用 8 DIP，连续拼接的边使用 0 DIP。具体边与半径看模板，例如 NavigationView 的内容层只对左上角使用 8 DIP。[Gallery Geometry](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/Geometry/GeometryPage.xaml#L141-L237) · [NavigationView 几何资源](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/NavigationView/NavigationView_themeresources.xaml#L215-L269)
- 官方图标页展示 Segoe Fluent Icons 字体，Fluent NSH 使用微软 Fluent System Icons SVG。选择符合语义的图标和对应的原生尺寸、方向与样式。图形绘制尺寸和控件可点击区域分别按模板核对。[Gallery Iconography](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/Iconography/IconographyPage.xaml) · [本地图标 API](../src/icons.rs)

## 常用控件基准

| 控件 | WinUI 默认值 | 官方模板 |
| --- | --- | --- |
| Button | 14 Regular，内边距左／上／右／下为 11／5／11／6，圆角 4。默认样式未设统一的 96 DIP 最小宽度。Default、Accent、Subtle 三套外观各自用上表的填充与状态资源；Accent 的填充是不透明的 `SystemAccentColorDark1`（深色 `Light2`），悬停与按压只降不透明度。参数、状态矩阵与边框规则见 [Button](controls/button.md)。 | [Button](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/CommonStyles/Button_themeresources.xaml#L152-L318) |
| Border | 没有默认模板、视觉状态或自身 UIA peer；`Background` / `BorderBrush` 默认 `null`，`BackgroundSizing` 默认 `InnerBorderEdge`，`BorderThickness` / `CornerRadius` / `Padding` 默认 0，`BackgroundTransition` 默认 `null`。布局预留描边与内边距（透明描边也占位），空边框量到描边加内边距，不裁剪子元素到圆角。仅 `Background` 可过渡：`BrushTransition` 默认 150 ms 线性 RGB（1 ms–24 天夹取）；`BorderBrush` 与几何即时；`null` 目标即时，`null` → 颜色淡入，中断从当前色重播完整时长，减少动效即时。参数、限制与证据见 [Border](controls/border.md)。 | [Border.cpp](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/core/core/elements/Border.cpp) · [WUCBrushManager](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/components/brushes/WUCBrushManager.cpp) |
| DropDownButton | 与 Button 同一套填充、边框、圆角和 83 ms 填充过渡，右侧多一个 12×12 的 chevron（左间距 8），内容与 chevron 都标 `AccessibilityView="Raw"`。chevron 静止取 `TextFillColorSecondary`、悬停与按下取 `Tertiary`、禁用取 `Disabled`，悬停不位移；按下约 151 ms 下移 1.875 DIP，松开在 300 ms 内先回弹至静止位上方 0.75 DIP，再归位。展开期间没有独立视觉状态。`fluent_drop_down_button`／`fluent_drop_down_icon_button` 使用官方关键帧与轮廓；菜单规格与验证见 [DropDownButton](controls/drop-down-button.md)。 | [DropDownButton](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/DropDownButton/DropDownButton.xaml) |
| SplitButton | 两半共用 32 DIP 高、4 DIP 圆角与 1 DIP 描边：主半最小 35 DIP、按内容测量，次半固定 35 DIP，中间 1 DIP 分隔线；整个控件一个 Tab 停靠点，主半执行动作，次半打开 Flyout，Enter／Space 激活主半，F4 与 Alt+Down 打开菜单。悬停与按下只作用于指针所在的一半，展开时两半同按。`fluent_split_button` 使用同一套填充与 83 ms 过渡；`ToggleSplitButton` 增加受控勾选态，勾选时改用强调色填充、描边与前景，并由 `press` 前执行的 `on_checked_change` 驱动。规格与验证见 [SplitButton](controls/split-button.md)。 | [SplitButton](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/SplitButton/SplitButton.xaml) |
| CheckBox | 标记框 20、圆角 4、1 DIP 描边，默认最小宽 120、最小高 32，文字左间距 8、上内边距 5。勾是 Lottie 路径 `trim`：画入 316.7 ms（19 帧、`cubic-bezier(0.55,0,0,1)`），抹除 66.7 ms（4 帧、`cubic-bezier(0.167,0.167,0.833,0.833)`）；填充、描边与文字颜色全部即时切换。参数、状态矩阵与动画拆解见 [CheckBox](controls/checkbox.md)。 | [CheckBox](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/CommonStyles/CheckBox_themeresources.xaml#L270-L324) |
| RadioButton | 外圈 20、圆角全圆、1 DIP 描边，默认最小宽 120、最小高 32，圆环与文字都距行顶 6 DIP、文字左间距 8。内点元素 12 DIP、带 1 DIP 同色内缩，可见白点静止 10、悬停 12、按下 8（250 ms、`cubic-bezier(0,0,0,1)`，减少动效即时）；按住未选项另浮现 `PressedCheckGlyph` 白点，4 → 10 DIP（可见 8）167 ms；圆环与文字颜色瞬时切换。`RadioButtons` 容器标题 14 DIP、下边距 8，行距 8、列距 7。参数、状态矩阵与动画拆解见 [RadioButton](controls/radio-button.md)。 | [RadioButton](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/CommonStyles/RadioButton_themeresources.xaml#L194) · [标记模板](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/CommonStyles/RadioButton_themeresources.xaml#L367-L376) · [RadioButtons](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/RadioButtons/RadioButtons_themeresources.xaml) |
| HyperlinkButton | 盒高 32、内边距 11／5／11／6、圆角 4、1 DIP 透明边框，14 Regular，默认无下划线。文字取 `AccentTextFillColorPrimary`／`Secondary`／`Tertiary`：浅色是 `SystemAccentColorDark2`／`Dark3`／`Dark1`，深色是 `Light3`／`Light3`／`Light2`；禁用是 36 % 中性色。背景取 `SubtleFillColor` 的透明／`Secondary`／`Tertiary`，只有背景有 83 ms 过渡，文字瞬切。高对比度的静止、悬停、按下、禁用前景分别为 `Hotlight`／`WindowText`／`Highlight`／`GrayText`，四态背景透明。链接的地址由 Fluent 构造参数提供；规格与验证见 [HyperlinkButton](controls/hyperlink-button.md)。 | [HyperlinkButton](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/CommonStyles/HyperlinkButton_themeresources.xaml) |
| RepeatButton | 与 Button 共用 Default 外观：盒高 32、内边距 11／5／11／6、圆角 4、1 DIP 边框。采用 WinUI 默认 `ClickMode=Press`，按下即报一次，之后按 `Delay`（默认 250 ms）等待、按 `Interval`（默认 250 ms）重复，松开、指针移出或禁用即停；按住 Space／Return 同样重复。规格与验证见 [RepeatButton](controls/repeat-button.md)。 | [RepeatButton](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/CommonStyles/RepeatButton_themeresources.xaml) |
| ToggleSwitch | 轨道 40×20、圆角 10、最小宽 154；滑块容器 20、静止圆点直径 12（悬停 14、按压 17×14 胶囊并让外缘留 3，行程 20）。标题下间距 4，轨道上下留白各 10，轨道与内容间距 12，行高 40；字号 14。轨道用双层 83 ms 线性交叉淡入，滑块 167 ms `cubic-bezier(0,0,0,1)`，按下时圆点先移位再用 83 ms 补间为胶囊，内容与圆点颜色即时切换。参数与状态矩阵见 [ToggleSwitch](controls/toggle-switch.md)。 | [ToggleSwitch](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/CommonStyles/ToggleSwitch_themeresources.xaml#L507-L515) |
| ContentDialog | 卡片居中、无外层边距，宽 320–548、高 184–756 DIP，圆角 8、1 DIP 描边（高对比度 2），背景 `SolidBackgroundFillColorBase`，32 DIP 阴影；标题 20 Semibold（最多 2 行、下边距 12），正文 14，内容区与命令区各 24 DIP 内边距。内容区底色 `ContentDialogTopOverlay`（浅色不透明白、深色 #0DFFFFFF、高对比度透明），底边 1 DIP `ContentDialogSeparatorBorderBrush`。命令区 `* / 0或8 / 0或* / 8 / *`，主操作居左、Cancel 居右、等宽拉伸，间距 8。遮罩 `ContentDialogSmokeFill`（30% 黑，高对比度用 80% 窗口底色的系统色）。动效：打开卡片绕中心 1.05→1.0，250 ms `cubic-bezier(0,0,0,1)`；关闭 1.0→1.05，167 ms 同曲线；卡片与遮罩透明度均 83 ms 线性；减少动效即时。初始焦点依次为内容首个可聚焦元素、默认按钮、首个命令按钮；退出期间关闭命中测试、按钮不禁用；点击遮罩不关闭。按钮文字均可省略：单按钮占右半列，双按钮各占一半，全部隐藏时折叠命令区；`DefaultButton = None` 时没有按钮使用 Accent，初始焦点落到首个命令按钮。 | [主题资源](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/CommonStyles/ContentDialog_themeresources.xaml#L12-L18) · [内容模板](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/CommonStyles/ContentDialog_themeresources.xaml#L223-L249) · [代码](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/dxaml/lib/ContentDialog_Partial.cpp) · [转场](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/dxaml/lib/LayoutTransition_partial.cpp) |
| TextBox | 正文 14，默认 Header 字重 Normal。表单自定义标签按实际语义选择排版角色。 | [字体默认值](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/CommonStyles/TextBox_themeresources.xaml#L181-L188) · [Header 模板](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/CommonStyles/TextBox_themeresources.xaml#L335) |
| RatingControl | 星形字号 32、行高 32，星形按 `FontSize / 2` 绘制，星间距默认取「实测星宽 − 字号」（`MUX_RatingControlDefaultFontInfo` 字形 E735/E734），标题左间距 12、标题字号默认 `Caption`。**没有缩放动效**：`Scale.X/Y` 的表达式动画 `max(-0.0005 * scalar * (starCenter − focal)^2 + scalar, 0.5)` 自始存在，但 WinUI 3 从不改写焦点（`starsScaleFocalPoint` 恒为 `c_noPointerOverMagicNumber = -100`），任何星都取到下限 `0.5`，所以星恒以 16 DIP 绘制；悬停只改填充（`ceil` 到整星）与 `CommonStates` 画刷，且即时切换。按下星带捕获指针，**释放**时按 `ceil(x / 实际星带宽 * MaxRating)` 提交（可负，从而支持拖出清除）；`IsClearEnabled` 时点已满值星清除，`PlaceholderValue` 只在 `Value = -1` 时显示。 | [主题资源](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/RatingControl/RatingControl_themeresources.xaml)和[模板](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/RatingControl/RatingControl.xaml)和[代码](https://github.com/microsoft/microsoft-ui-xaml/blob/main/controls/dev/RatingControl/RatingControl.cpp) |
| CalendarDatePicker | 字段最小高 32、圆角 4、四边 1 DIP，标题 14/20 且下边距 8，日期文字 14/20、左 12 下 2，右侧 32 DIP 图标列居中 12 DIP 日历图标；占位默认 `select a date`，默认范围 `today` 前后 100 年，组标签默认隐藏、邻月日期默认显示。字段状态（Normal/PointerOver/Pressed/Disabled + Selected）全部离散切换，无 BrushTransition。浮层圆角 8、内边距 0、与字段间隙 4 DIP，复用现有 CalendarView 而不自绘；CalendarDatePicker 模板清空 FlyoutPresenter 的边框与内边距，只保留 CalendarView 自己的 1 DIP 边框（高对比度也是 1 DIP，区别于通用 FlyoutPresenter 的 2 DIP）。PopupThemeTransition：位移 ±50 DIP / 367 ms / `cubic-bezier(0.1,0.9,0.2,1.0)`，透明度线性 83 ms 延迟 83 ms 淡入，关闭保持平移 0 并线性 83 ms 淡出。背景用 `surface` 实色近似官方 Acrylic + `ControlFillColorInputActive`。参数、状态矩阵、动画轨迹与偏差见 [CalendarDatePicker](controls/calendar-date-picker.md)。 | [模板](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/CommonStyles/CalendarDatePicker_themeresources.xaml) · [CalendarView 模板](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/CommonStyles/CalendarView_themeresources.xaml) |
| Flyout | 任意内容的轻关闭浮层，锚定在按钮触发器上，默认 `Top`，支持 13 种 `FlyoutPlacementMode`（含 `Full`）。Presenter 圆角 8 DIP、描边 1 DIP（高对比度 2 DIP，`SurfaceStrokeColorFlyoutBrush` / `ink`）、内边距 16/15/16/17、宽 96–456 DIP、高 40–758 DIP、阴影 32 DIP、背景 `AcrylicInAppFillColorDefaultBrush` 的实色回退（高对比度 `surface`）；与触发按钮间隙 4 DIP、距工作区安全边 4 DIP；`Full` 居中填充窗口内容区（四边 4 DIP，受 456×758 DIP 限制）。`PopupThemeTransition`：按主边 ±50 DIP / 367 ms / `cubic-bezier(0.1,0.9,0.2,1.0)`，透明度线性 83 ms 延迟 83 ms 淡入，关闭保持位移为 0 并线性 83 ms 淡出；`Full` 只有延迟淡入。外部按压由透明盾牌拦截不穿透下层，焦点经 `focus_on_open` 注册并在关闭后返回触发按钮。参数、状态矩阵、动画轨迹与偏差见 [Flyout](controls/flyout.md)。 | [FlyoutPresenter](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/CommonStyles/FlyoutPresenter_themeresources.xaml) · [FlyoutBase](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/dxaml/lib/FlyoutBase_partial.cpp) |
| DatePicker | 字段最小宽 296 / 最大宽 456、高 32、圆角 4、四边 1 DIP；列权重 78/132/78，列间 1 DIP 分隔线（项目统一宽度），标题 14/20 下边距 4，文字 14/20。浮层宽同字段、高 398、圆角 4、1 DIP 描边、背景 `surface`、32 DIP 阴影；内部 355 DIP 主机区 + 41 DIP Accept/Dismiss 行，高亮行 40 DIP 居中于 157.5 DIP；项高 40、选中背景 `subtle_fill_hover` / 前景 `on_accent`，Accept/Dismiss 按钮高 33、图标 16；上下箭头用本地 `caret_up` / `caret_down`（12 px Filled，16 DIP，同 CalendarView），按钮底色不透明 `surface` 并叠加悬停/按下填充，列内步进与导航区抑制行悬停。未夹取时浮层中心在字段中心下方 20.5 DIP（顶边在字段顶边上方 162.5 DIP）；近边缘按工作区夹取。字段与按钮状态即时切换；浮层用 `PickerFlyoutThemeTransition` 打开 250 ms 50%→100% 裁剪扩展，曲线 `cubic-bezier(0,0,0,1)`，裁剪中心按实际放置偏移计算；关闭按项目要求无动画直接卸载。参数、状态、动画轨迹与偏差见 [DatePicker](controls/date-picker.md)。 | [DatePicker 模板](https://github.com/microsoft/microsoft-ui-xaml/tree/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/DatePicker) |
| TimePicker | 字段最小宽 242 / 最大宽 456、高 32、圆角 4、四边 1 DIP；等宽星号列 `* / Auto / * / Auto / *`，列间 1 DIP 分隔线，标题 14/20 下边距 4，字段文字 14/20、内边距上 3 下 6 且居中。浮层宽同字段、高 398、圆角 4、1 DIP 描边、背景 `surface`、32 DIP 阴影；内部 355 DIP 主机区 + 41 DIP Accept/Dismiss 行，高亮行 40 DIP 跨全部列并居中于 157.5 DIP；项高 40、选中背景 `subtle_fill_hover` / 前景 `on_accent`，Accept 与 Dismiss 均为左 2 右 4 外边距、高 33、图标 16。12 小时制三列（含时段），24 小时制两列；位置与 `PickerFlyoutThemeTransition` 同 DatePicker（打开 250 ms 50%→100% 裁剪扩展，曲线 `cubic-bezier(0,0,0,1)`，裁剪中心按实际放置偏移计算；关闭无动画直接卸载；上下箭头同 CalendarView 的 caret SVG，按钮不透明底并叠加悬停/按下填充）。参数、状态、动画轨迹与偏差见 [TimePicker](controls/time-picker.md)。 | [TimePicker 模板](https://github.com/microsoft/microsoft-ui-xaml/tree/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/TimePicker) |
| TeachingTip | 包装层（`TailOcclusionGrid`）最小宽 320 / 最大宽 336、最小高 40 / 最大高 520，内容根四边各让 8 DIP 尾巴槽 → 宽 304–320、高 24–504；圆角 8、内容内边距 12、内容根与尾巴描边 `SurfaceStrokeColorDefault`（`#66757575`，高对比度窗口文字色）四边 1 DIP、尾巴长边 20 / 可见短边 8（几何短边 10 扣 2 遮挡）/ 边距 10，尾巴斜边在内容根外缘收口；图标 20 与标题/副标题块垂直居中；标题关闭为 40×40 命中区内缩 32×32 可见按钮（圆角 4、1 DIP 描边、字形 16），页脚按钮高 32、两列等宽、间距 8、行上边距 12，内容根阴影高度 32。带目标时按 14 种模式与 `MinimumTipEdgeToTailCenter=28` 放置并回退，无目标贴边留 24 DIP；轻关闭用 `TeachingTipTransientBackground`（Acrylic）并隐藏标题关闭按钮。`CreateExpandAnimation` 300 ms `cubic-bezier(0.1,0.9,0.2,1.0)`、`CreateContractAnimation` 200 ms `cubic-bezier(0.7,0,1,0.5)`，只缩放包装层并同步插值 `Translation.Z`（32 / 0.01），无透明度淡出；`IsAnimationsEnabled` 为假直接到终态。本库阴影为静态 32 DIP 近似、渲染在宿主 overlay 而非独立弹窗。参数、状态与验证见 [TeachingTip](controls/teaching-tip.md)。 | [TeachingTip 模板](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/TeachingTip/TeachingTip.xaml) · [主题资源](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/TeachingTip/TeachingTip_themeresources.xaml) · [动画代码](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/TeachingTip/TeachingTip.cpp#L1640-L1737) |
| Canvas | 继承 `Panel` 而非 `Control`，没有模板、视觉状态或默认动画。`Canvas.Left` / `Canvas.Top` 默认 `0`（DIP，从左上角起算的物理坐标，RTL 不镜像），`Canvas.ZIndex` 默认 `0`、有效范围 `±1,000,000`，值越大越先绘制与命中，相等保持声明顺序，负值位于默认层之后；`Panel.Background` 默认 `null`，不裁剪子元素。期望尺寸恒为 `0 × 0`，每个子元素以 `∞ × ∞` 测量并按自身期望尺寸排列，负坐标和越界子元素保留；自动尺寸父容器不会把它撑开，需要显式宽高或父容器拉伸。参数与偏差见 [Canvas](controls/canvas.md)。 | [Canvas 源码](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/core/core/elements/canvas.cpp) |

| ColorPicker | 纵向模板根面板宽 312–392、内边距 0／4；取色面 256–336 方形、圆角 4，行下间距 16；预览列宽 44、左距 12，与取色面等高。明度 / Alpha 滑块行高 32，轨道 12 高、圆角 6（上 10），18 DIP 滑块盒画成 22 DIP 圆盘 + 10 DIP 内点；选框 16（按下 48）、2 DIP 描边，悬停不透明度 0.8。More 按钮最小 120×32；文本网格下拉与通道字段宽 120、Hex 132，通道字段上距 12、标签间距 8。模板没有 Storyboard / BrushTransition，状态即时切换。参数与偏差见 [ColorPicker](controls/color-picker.md)。 | [ColorPicker](https://github.com/microsoft/microsoft-ui-xaml/blob/main/controls/dev/ColorPicker/ColorPicker.xaml) · [ColorSpectrum](https://github.com/microsoft/microsoft-ui-xaml/blob/main/controls/dev/ColorPicker/ColorSpectrum.xaml) |

## WinUI Gallery 页面约定

控件示例页使用 Title（28 Semibold）。窗口宽度达到 641 DIP 时，页标题左右边距为 36、上边距为 24。窄版分别为 16 和 12。示例标题及 Settings 分组标题使用 Body Strong（14 Semibold）。官方 `ControlExample` 的预览区内边距为 12，选项区为 16，窗口窄于 740 DIP 时选项移到预览下方。[ItemPage](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Pages/ItemPage.xaml#L45-L99) · [641 DIP 资源](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/App.xaml#L58-L61) · [PageHeader](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Controls/PageHeader.xaml#L32-L40) · [Settings](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Pages/SettingsPage.xaml#L12-L19) · [ControlExample](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Controls/ControlExample.xaml)

左侧 NavigationView 的默认展开宽度为 320 DIP、紧凑栏为 48 DIP。Auto 模式在 641 和 1008 DIP 切换，分别对应最小、紧凑和展开三档。侧栏模式和 Gallery 示例布局各自使用对应的窗口宽度断点。[NavigationView 默认尺寸](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/NavigationView/NavigationView.idl#L174-L200)

## 无障碍与样式验收

- 用渲染后的前景和背景核对对比度。普通文字至少 4.5∶1，大字至少 3∶1，需要辨识的控件或图形至少 3∶1。高对比度下使用系统窗口、窗口文字、高亮和高亮文字等配对资源。跑过真实系统对比度主题时记录具体配色。[Gallery 对比度工具](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/AccessibilityColorContrast/AccessibilityColorContrastPage.xaml#L138-L221) · [Windows 对比度主题](https://learn.microsoft.com/windows/apps/design/accessibility/high-contrast-themes)
- 核对键盘焦点的可见性、顺序和按组件约定的方向键行为。UI Automation 检查角色、名称、选中或展开状态。依赖动态播报或焦点恢复的场景按影响范围用讲述人复验。[Gallery 键盘示例](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/AccessibilityKeyboard/AccessibilityKeyboardPage.xaml) · [Gallery 屏幕阅读器示例](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/AccessibilityScreenReader/AccessibilityScreenReaderPage.xaml)
- 显示 DPI 与 Windows **文字大小 100%–225%** 独立核验。检查窄窗口中长文本、正文换行、控件高度和可滚动范围。涉及动画或材质时按范围检查减少动效和关闭透明效果的回退。[Windows 文字缩放](https://learn.microsoft.com/windows/apps/develop/input/text-scaling) · [本地验证矩阵](code-standards.md#验证矩阵) · [Windows 验证记录](validation-windows.md)
