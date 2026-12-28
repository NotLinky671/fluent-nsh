# CalendarDatePicker

[Learn](https://learn.microsoft.com/windows/apps/develop/ui/controls/calendar-date-picker) · [Gallery](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/CalendarDatePicker/CalendarDatePickerPage.xaml) · [控件模板](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/CommonStyles/CalendarDatePicker_themeresources.xaml) · [CalendarView 模板](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/CommonStyles/CalendarView_themeresources.xaml) · [FlyoutBase](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/dxaml/lib/FlyoutBase_partial.cpp)

`fluent_calendar_date_picker` 是一个 32 DIP 的日期字段：有值时显示格式化后的日期，无值时显示占位文字；打开后在字段下方显示**现有 [CalendarView](calendar-view.md)** 的独立浮层，不另画日历。选中日期即写回回调并关闭浮层，再次激活已选日期则清空日期并保持打开。浮层复用的 CalendarView 负责月/年/年代切换、日期网格、导航与网格动效；本控件负责字段、日期约束、格式化、浮层锚定与 PopupThemeTransition。

源码在 [`src/controls/calendar_date_picker.rs`](../../src/controls/calendar_date_picker.rs)，单测在 [`src/controls/calendar_date_picker/tests.rs`](../../src/controls/calendar_date_picker/tests.rs)，独立样张在 [`showcase/src/bin/calendar_date_picker.rs`](../../showcase/src/bin/calendar_date_picker.rs)，原生探针在 [`scripts/windows/smoke_calendar_date_picker.py`](../../scripts/windows/smoke_calendar_date_picker.py) 与[反例测试](../../scripts/windows/test_smoke_calendar_date_picker.py)。实测记录见 [Windows 验证记录](../validation-windows.md)。

## 入口与参数

### `fluent_calendar_date_picker`

```rust
fluent_calendar_date_picker(
    date: impl Into<Prop<Option<CalendarDate>>>,
    settings: CalendarDatePickerSettings,
    change: impl Fn(Option<CalendarDate>) + 'static,
) -> impl IntoElement
```

### `fluent_calendar_date_picker_with_open`

```rust
fluent_calendar_date_picker_with_open(
    date: impl Into<Prop<Option<CalendarDate>>>,
    settings: CalendarDatePickerSettings,
    open: impl Into<Prop<Option<bool>>>,
    default_open: bool,
    on_open_change: impl Fn(bool) + 'static,
    change: impl Fn(Option<CalendarDate>) + 'static,
) -> impl IntoElement
```

`open` 是受控开合值；`None` 时组件在本地应用请求，`Some(open)` 以调用方为准。`default_open` 只初始化非受控开合状态，`on_open_change` 在拟改变开合时收到请求。非受控入口等价于 `open = None`、`default_open = false`、空 `on_open_change`。

### `CalendarDatePickerSettings`

| 字段 | 类型 / 默认值 | 对应 WinUI 属性与说明 |
| --- | --- | --- |
| `header` | `Prop<Option<SharedString>>`，`None` | `Header`。字段上方标题，同时作为字段可访问名称；`None` 隐藏标题行。 |
| `placeholder` | `Prop<SharedString>`，`"select a date"` | `PlaceholderText`。没有日期时显示。 |
| `date_format` | `Prop<Option<SharedString>>`，`None` | `DateFormat`。WinUI 日期时间模板，例如 `"{year.full}-{month.integer(2)}-{day.integer(2)}"`；`None` 或空串使用区域短日期。 |
| `language` | `Prop<CalendarLanguage>`，`English` | 字段日期文字和悬浮日历的语言。`System` 读取系统偏好，`Tag(...)` 传 BCP 47 标签。 |
| `identifier` | `Prop<CalendarIdentifier>`，`Gregorian` | 悬浮日历的纪年/历法；公开日期键仍是公历。 |
| `today` | `CalendarDate`，构造时本地当天 | 今天高亮和 `IsOutOfScope` 等日历锚点；按值读取一次。 |
| `min_date` | `Prop<Option<CalendarDate>>`，`None` | `MinDate`。`None` 为 `today` 年份减 100 的 1 月 1 日（不小于公元 1 年）。 |
| `max_date` | `Prop<Option<CalendarDate>>`，`None` | `MaxDate`。`None` 为 `today` 年份加 100 的 12 月 31 日（不超过 9999 年）。 |
| `group_labels` | `Prop<bool>`，`false` | `IsGroupLabelVisible`。透传给 CalendarView 的月/年组标签。 |
| `out_of_scope` | `Prop<bool>`，`true` | `IsOutOfScopeEnabled`。透传相邻月份日期显示。 |
| `disabled` | `Prop<bool>`，`false` | `IsEnabled` 的反向表示。禁用时字段不打开、不悬停/按下，日历内选择与导航也被禁用；打开中变为禁用时浮层保持挂载但日历不可交互（官方 `OnIsEnabledChanged` 也只更新视觉状态）。 |

带链式构造器：`.header(...)`, `.placeholder(...)`, `.date_format(...)`, `.language(...)`, `.identifier(...)`, `.today(...)`, `.min_date(...)`, `.max_date(...)`, `.range(min, max)`, `.group_labels(...)`, `.out_of_scope(...)`, `.disabled(...)`。

### 值与回调语义

- `date` 由调用方持有；`change` 是提案。实现不保留用户选中的日期，只有调用方把它写回 `date`，字段和日历选中态才更新。
- 构造时若 `date` 越出有效日期范围或 `[min_date, max_date]`，显示与日历使用夹取后的日期；`effect` 会把夹取后的值作为一次 `change` 回传。`min_date > max_date` 时两者互换。运行中约束响应式变化也会重新夹取和通知。
- 在浮层中点击某一天：先请求关闭浮层，再调用 `change(Some(date))`；受控开合时 `on_open_change(false)` 先于日期回调发生。
- 再次点击已选中的那一天：`change(None)`，日期清空，浮层保持打开（与 WinUI `CalendarDatePicker::OnSelectedDatesChanged` 一致）。
- 点击浮层外区域、按 `Escape`、点击字段、选择其他日期都请求关闭；关闭路径不改变日期，不重复触发 `change`。
- 无选中日期时打开日历以 `today` 为显示页；有日期时以当前有效日期为显示页。`display_date` 在浮层挂载时读取一次，之后停留在用户翻到的页。

## 样式与几何

| 项 | 值 | 依据 |
| --- | --- | --- |
| 整体宽度 | 由父容器决定；样张字段宽 300 DIP | 模板字段没有固定宽度。 |
| 标题 | 14 DIP / 20 DIP 行高，下边距 8 DIP；常规 `ink`，禁用 `disabled_text` | `CalendarDatePickerTopHeaderMargin` 与模板 `HeaderContentPresenter`。 |
| 字段高度 / 圆角 / 描边 | 最小高 32 DIP，圆角 4 DIP，四边 1 DIP 描边 | `MinHeight=32`、`ControlCornerRadius`、`CalendarDatePickerBorderThemeThickness=1`。 |
| 字段文字 | 14 DIP / 20 DIP 行高，左内边距 12 DIP，下内边距 2 DIP；单行截断 | 模板 `DateText` 与 `ControlContentThemeFontSize`。 |
| 日历图标列 | 固定 32 DIP 列，居中绘制 12 DIP 的 `calendar` Regular 图标 | 模板第三列 `Width=32`、`FontSize=12`；用仓库内置 Fluent System Icons 的 `calendar` 替代 Segoe Fluent Icons `E787`。 |
| 字段焦点环 | 外扩 4 DIP、粗 2 DIP、圆角 7 DIP、颜色 `focus`，只在 `focus-visible` 显示 | 复用交互模块的焦点环样式；不改变字段尺寸。 |
| 浮层位置 | 下方，距字段 4 DIP；显示区域不足时按 NSH 锚定规则翻到上方 | 模板 `Placement="Bottom"`、`FlyoutMargin=4`；`ShouldConstrainToRootBounds="False"` 的窗口化弹出在官方实现中按显示器可用区域定位，NSH 锚定浮层同样按显示器工作区计算。 |
| 浮层圆角 / 留白 | 外圆角 8 DIP，内边距 0，字段与浮层间隙 4 DIP | `OverlayCornerRadius`、`FlyoutPresenter Padding=0`、`FlyoutMargin=4`；包装层与 CalendarView 共用该圆角。 |
| 浮层描边 | 1 DIP，四边同色；常规 `p.border`，高对比度 `ink`（匹配 CalendarView 自己的描边） | CalendarDatePicker 模板把 `FlyoutPresenter.BorderThickness` 清为 0，边框来自内部 CalendarView 的 `BorderThickness=1`（高对比度也为 1，见 `CalendarView_themeresources.xaml`），不是通用 `FlyoutPresenter` 的 1 DIP / 高对比度 2 DIP。 |
| 浮层填充与阴影 | `p.surface` 实色（浅色 `#FFFFFF`，深色 `#292929`，高对比度主题底色），32 DIP 主题阴影 | 官方 `FlyoutPresenterBackground=AcrylicInAppFillColorDefaultBrush`，其上 CalendarView 使用 `ControlFillColorInputActiveBrush`；NSH 独立弹窗不能直接模糊宿主，使用实色近似，阴影沿用主题深度。 |
| CalendarView 尺寸 | 286 DIP 宽、332 DIP 高，含 1 DIP 外边框后浮层约 288 × 334 DIP | 复用 `fluent_calendar_view_with` 的 286 DIP 根布局与 48 DIP 标题 + 284 DIP 网格；浮层不加通用 FlyoutPresenter 的额外内边距。 |

浮层结构为：`overlay` 锚定字段、`placement(Bottom)`、`offset(4)`、`margin(4)`，内部包装层绘制圆角 8 DIP、1 DIP 边框、背景、裁剪、阴影并绑定位移动画和透明度动画，内层直接放入 `fluent_calendar_view_with(...)` 生成的 CalendarView。

## 状态矩阵

CalendarDatePicker 模板的 `CommonStates` 和 `SelectionStates` 全部使用 `DiscreteObjectKeyFrame KeyTime="0"`，没有 `BrushTransition`，字段外观即时切换。优先级：`Disabled` 高于 `Pressed`，高于 `PointerOver`，高于 `Normal`；日期非空且启用时再应用 `Selected`（`SelectionStates` 在公共状态之后，`Selected` 对文字与图标取主前景色）。浅色/深色按页面 `#F3F3F3` / `#202020` 合成半透明填充。

| 状态 | 字段背景 | 字段描边 | 日期 / 占位文字 | 图标 | 标题 | 浮层 |
| --- | --- | --- | --- | --- | --- | --- |
| Normal / Unselected | `control_fill`（`ControlFillColorDefault`） | 顶/左右 `CONTROL_EDGE`，底 `CONTROL_EDGE_STRONG`（近似 `ControlElevationBorderBrush` 纵向渐变） | `ink` | `muted` | `ink` | 关闭 |
| PointerOver | `control_fill_hover`（`ControlFillColorSecondary`） | 同 Normal | `ink` | `muted`（`CalendarGlyphForegroundPointerOver`） | `ink` | 若已打开保持打开 |
| Pressed | `control_fill_pressed`（`ControlFillColorTertiary`） | 四边 `p.border`（近似 `ControlStrokeColorDefaultBrush`） | `muted`（`TextFillColorSecondary`） | `muted` | `ink` | 若已打开保持打开 |
| Selected（有日期） | 同所在公共状态 | 同所在公共状态 | `ink`（`TextForegroundSelected`）；按下时仍按 `Pressed` 的次级色 | `ink`（`CalendarGlyphForegroundSelected`） | `ink` | 关闭或打开 |
| Disabled | `control_fill_disabled` | 四边 `p.border` | `disabled_text` | `disabled_text` | `disabled_text` | 阻止打开；若已打开则保持挂载但日历禁用 |
| HighContrast 预览（普通/选中） | `button_face`（黑） | `ink`（白） | Normal `ink`；Selected 悬停/按下 `action`（黄） | Normal `ink`；Selected 悬停/按下 `action` | `ink` | 主题底色、1 DIP `ink` 边框 |
| HighContrast 悬停 | `highlight_text`（黑，`SystemColorHighlightTextColorBrush`） | `action`（`HighlightColor`） | `action` | `action` | `ink` | 同左 |
| HighContrast 按下 | 主题底色（黑） | `action` | `action` | `action` | `ink` | 同左 |
| HighContrast 禁用 | 主题底色（黑） | `disabled_text`（灰，`GrayText`） | `disabled_text` | `disabled_text` | `disabled_text` | 阻止打开；若已打开保持挂载但日历禁用 |

摘要：字段颜色是离散切换；浮层开合才使用 PopupThemeTransition。字段透明填充沿用 NSH 的半透明叠层，`p.border` 在 NSH 中作为 CalendarView 描边色近似，未引入新的主题 token。

## 浮层内的 CalendarView

浮层不是本控件自绘的日历，而是复用现有的 [`fluent_calendar_view_with`](../../src/controls/calendar_view.rs)（`calendar_view` 的内部入口），新增能力只有：

- `CalendarViewRange` 把 `MinDate` / `MaxDate` 传入日期网格：超出范围的日期格禁用且不可选，翻页和上钻页被夹到范围，当前页范围不重叠的导航按钮禁用，跨月/跨年翻页不会移出有效范围。
- `framed = false` 跳过 CalendarView 自己的 4 DIP 圆角、1 DIP 边框与 `surface` 背景，改由本控件包装层提供 8 DIP 圆角、1 DIP 边框、`surface` 与阴影。
- `grid_ref` 在打开后接收焦点，使方向键、PageUp/PageDown、Ctrl+↑/↓、Enter/空格在网格内工作；关闭时焦点返回字段。
- 单选模式：点击其他日期产生 `Some(date)`；再次点击已选日期产生空向量，从而清空日期并保持打开。日期约束同时禁止选择范围外日期。
- `display_date` 使用当前有效日期或 `today`，`group_labels`、`out_of_scope`、`language`、`identifier`、`disabled` 原样转发。

CalendarView 自己的层级切换（旧层 150 ms 退出 / 新层 350 ms 缩放淡入）和翻页动画保持不变，见 [CalendarView](calendar-view.md)。探针在浮层上检查了 CalendarView 的月份标题按钮、42 个 ISO 日期按钮和 7 个星期文本，证明浮层确实挂载了 CalendarView，而不是另一套手绘日历。

## 日期格式化与全球化

字段文字使用共享 [全球化模块](../../src/globalization/mod.rs) 的 `Calendar::format(date, template)`：

- `date_format` 为空时使用当前语言/历法的本地短日期模板（Windows `shortdate`；macOS `yMd` 本地化模板）；非空时按 WinUI `DateTimeFormatter` 模板解析，例如 `{year.full}`, `{month.integer(2)}`, `{day.integer(2)}`, `{month.full}`, `{dayofweek.full}`。
- Windows 使用 `Windows.Globalization.DateTimeFormatter::CreateDateTimeFormatterContext`（带语言、区域、历法上下文）和 `FormatUsingTimeZone`，按模块现有规则去掉系统插入的 LRM `U+200E`；自定义 formatter 按模板缓存最多 16 项，格式化文本按 (日期, 模板) 缓存最多 1024 项。
- macOS 用 Foundation `NSDateFormatter` 和模板到 `NSDateFormatter` pattern 的映射；不支持的 token 在映射中略去。
- 非原生平台或构造失败时使用模块内的回退格式化器，支持上述标量 token、`year.abbreviated`、`month.abbreviated`、`dayofweek.abbreviated`、`era.full` / `era.abbreviated` 等已有回退项；未知 token 不输出文本。所有路径保持公历日期输入，按目标历法取月/年标签。
- 切换语言或历法会实时重新生成字段文字和浮层标题/网格；字段文字过长时截断，不扩高字段。

## 动效

### PopupThemeTransition 拆解

依据 `CalendarDatePicker_themeresources.xaml` 的 `Flyout` 模板与 `FlyoutBase_partial.cpp` 中 `PopupThemeTransition` 的 storyboard 参数：浮层使用 `Placement="Bottom"`、`ShouldConstrainToRootBounds="False"`，窗口化弹出按显示器可用区域定位。官方故事板在打开时平移 50 DIP（`Bottom` 为 `-50`，`Top` 为 `+50`）、367 ms、`cubic-bezier(0.1,0.9,0.2,1.0)`；透明度从 0 到 1、线性 83 ms，延迟 83 ms。关闭时平移归零，透明度从当前值线性 83 ms 到 0，无延迟。关闭/中断时旧动画不得在稍后覆盖新状态。

| 触发 / 起态 → 终态 | 层与属性、起止值、轴心或裁剪 | 延迟、时长、曲线 / 关键帧 | 中断策略、减少动效终态 | 上游依据、实现差异、观测量 |
| --- | --- | --- | --- | --- |
| 字段激活，关闭 → 打开（Bottom） | 浮层整体位移：y 从 `-50` DIP 到 `0`；透明度从 `0` 到 `1`；无缩放、无裁剪，阴影随浮层一起移动 | 位移 367 ms，`cubic-bezier(0.1,0.9,0.2,1.0)`；透明度线性 83 ms，延迟 83 ms；二者在 `on_position` 后同一帧起算 | 再次打开时若正在关闭，从实时位移/透明度接续打开；减少动效时直接 `y=0`、`opacity=1`；打开途中关闭转入反向中断策略 | 上游 `PopupThemeTransition` 的 `FromVerticalOffset` 与 `Timeline`；多轮实测弹窗首次可见前约 90–120 ms（含 83 ms 透明延迟和窗口创建延迟），首可见帧顶边 Bottom 46→57、Top 69→56（150% DPI，首可见时已因快启曲线走完大部分位移），中间透明度样本如 48→62→83→102→120→139→184→215→255，淡入 73–89 ms（实测采样，官方 83 ms），位移在淡入完成后仍持续到约 308–330 ms。 |
| 字段激活，打开 → 关闭（点击字段 / Escape / 外部点击 / 选择日期） | 浮层整体位移保持 `y=0`（不移动）；透明度从当前值到 `0`；无缩放 | 线性 83 ms，无延迟 | 从当前透明度开始淡出；正在打开时关闭先 `y.set(0)` 把位移落到终态，再从当前透明度淡出，旧打开任务被代号取消；减少动效时立即卸载（保留焦点回焦） | 上游隐藏故事板将平移置 0、透明度线性淡出；关闭全程保持同一挂载窗口，不卸载或重建浮层。多轮实测顶边保持 57（±1 px 抗锯齿/子像素），样本如 255→235→193→161→…→45→12（字段）/ 255→240→214→…→69→12（空白处），淡出约 79 ms，最后可见后约 11–14 ms 卸载；关闭前窗体的透明边缘可使首帧顶边差 1 px，已在探针中以连续淡出段和 1 px 子像素容差单独记录。 |
| 打开途中再次点击字段（打开 → 关闭） | 位移立即落到终态 `y=0`；透明度从当前值继续淡出 | 淡出线性 83 ms；不再播放完整 367 ms 位移 | 旧打开动画取消，关闭结束后保持关闭；不会在 367 ms 后重新挂载 | 探针 `interrupt_show` 在首可见帧后立即再次点击字段：最近一次实测首可见帧 123.5 ms、顶部 44→57，关闭段落在终态 57 后透明度 44→40→32→24→17→13→2，最后可见于 209.0 ms 并在约 220.5 ms 卸载；结束 0.45 s 内无弹窗重挂载，日期与回调次数不变。 |
| 关闭淡出途中再次激活（关闭 → 打开） | 位移从实时值继续到 `0`；透明度从实时值继续到 `1`（重新打开不含 83 ms 延迟，位移仍用 367 ms 与同曲线；已有动画先停止） | 位移 367 ms 同曲线，透明度线性 83 ms | 取消旧关闭完成任务；重新打开后保持挂载，不因旧任务在淡出结束后卸载；减少动效时直接到终态 | 探针 `interrupt_hide` 在关闭淡出途中再次打开：最近一次实测淡出最低到透明度 182 后回升 184→191→…→249→255，顶部保持 57；0.30 s 内弹窗保持打开、状态 `Expanded`，日期未变。 |
| 按钮/字段状态变化（Normal ↔ PointerOver ↔ Pressed ↔ Disabled ↔ Selected） | 背景、描边、文字与图标颜色 | 0 ms，离散切换（`KeyTime="0"`） | 无动画；减少动效时相同 | 模板 `DiscreteObjectKeyFrame`；无 `BrushTransition`。探针只核对状态可观察结果与颜色，不将其误记为过渡。 |
| 日历月/年/年代切换与翻页 | 复用 CalendarView 的旧层退出与新层缩放淡入/页面位移 | 见 [CalendarView 动效](calendar-view.md#动效)；由 CalendarView 内部自行持有，不使用 PopupThemeTransition | 由 CalendarView 处理 | 本控件不另加动效层。 |

### 实现要点与容差

- 打开动画在 `overlay.on_position` 中取得实际 `Placement` 后设置首帧：Bottom 为 `-50` DIP、Top 为 `+50` DIP，先设 `y` 与 `opacity = 0`，再在 `request_animation_frame` 中启动位移和带延迟的透明度。这样布局尚未定位时不会误播；`Top` 的向上出场由 `translate_from(pos.placement)` 决定。
- 关闭动画先把 `y` 设为 `0`（保持终态高度，只做淡出），透明度用同一个 `AnimatedValue` 从当前值向 0；完成后才清除 `closing` / `positioned` / `mounted`。`generation` 记录每次开合，旧异步完成回调无法清除新状态。打开后把焦点移到 CalendarView 网格；关闭渲染后调用 `focus_back` 把焦点还给字段。
- 浮层挂载由独立 `mounted` 信号控制，`when` 只读 `mounted`，不读 `is_open || closing`：用户 `effect` 晚于 region 条件求值，若在 effect 中才把 `closing` 置真，`is_open` 变假的提交会先卸载浮层，再由 `closing` 重建窗口，表现为点击空白、字段或 Escape 关闭时窗口闪一下。现在打开时置 `mounted = true`，普通淡出结束、减少动效关闭提交或减少动效切换完成时才置 `mounted = false`，整个关闭轨迹保持同一窗口。
- 减少动效：打开直接设置终态并跳过 `request_animation_frame`；关闭在下一渲染提交卸载，先把焦点还给字段；打开/关闭途中系统或主题切到减少动效会立即停止动画并落到对应终态。最近一次探针 `reduced-motion` 实测首可见帧 36.6 ms 即顶边 57、透明度 255 的终态帧；关闭可见帧保持终态到 0.1 ms，10.2 ms 前卸载，期间无位移或中间透明度帧。
- 探针按 `PrintWindow` 帧记录时间与像素，时间以控件点击前的 `perf_counter` 为起点，受采样线程、窗口创建延时与 150% DPI 像素取整影响。因此：
  - 打开实测“首次可见”比弹窗窗口创建晚约 90–120 ms，包含官方 83 ms 透明延迟和约 7–37 ms 窗口/渲染延迟；`delay>=40 ms` 只用于发现透明延迟缺失或错位，不宣称等于 83 ms。
  - 淡入时间 62–100 ms 由可见中间帧计算，官方曲线 83 ms；阈值 `40..260 ms` 覆盖采样帧间隔和 PrintWindow 阻塞，同时要求至少两个中间透明度值。
  - 位移跟踪同一弹窗的左/右/上边界，实测首帧已经位于起点与终点之间（快启曲线的初期几乎完成全程）；不要求采样到 `-50` DIP 的原始首帧。顶部首帧到终点的实测差为 9–13 px，方向与单调性、至少 3 个不同位置和位移持续到淡入之后的断言共同发现方向反转、跳帧或把位移与淡入同时截断。
  - 关闭轨迹从首次可见到卸载必须始终连续挂载（点击字段、空白处、Escape 与中断路径均检查，不得出现 `None`/隐藏帧或窗口重建），淡出段允许最多 1 px 子像素/抗锯齿差，但不得出现 >1 px 的位移、不得透明度上升、必须最后消失。
- 未在真实 WinUI 环境逐帧采集同一操作的参考视频；上述上游参数来自固定提交的 XAML 与 C++ 源文件，实测是对本库原生窗口像素轨迹的验证。

## 键盘、焦点与辅助技术

- 字段是 NSH 原生可按压按钮：Tab 可聚焦；鼠标点击、`Enter`、`Space` 激活打开/关闭；禁用时不可聚焦/不可打开；UIA 暴露 Button 角色、名称（取 `Header`）、`has_popup`、`Expanded/Collapsed`（`ExpandCollapsePattern`）与禁用状态。
- 打开后调用 `grid_ref.focus()` 聚焦 CalendarView 网格：方向键按格/行移动、`PageUp`/`PageDown` 翻页、`Ctrl+↑`/`↓` 切换月/年/年代层级、`Enter`/空格激活日期；点击已选日期清空并保持打开；点击其他日期或按 `Escape` 关闭。点击浮层外（NSH `on_press_outside`）也关闭。关闭后焦点回字段。
- 浮层打开时 `pointer_events` 为 Auto，关闭淡出时为 None，避免淡出期间拦截输入。不可见字段与装饰节点标记为无障碍隐藏/原始视图，文本与图标不重复朗读。
- 日历网格节点继续沿用 CalendarView 的 UIA：日期按钮名称为 ISO 日期、公开选中与禁用状态，月份标题为按钮，星期为文本；当前 CalendarView 没有完整 Grid/Table 模式、禁选日外的密度条或滚动惯性。
- 已知无障碍偏差：官方 `CalendarDatePickerAutomationPeer` 为字段提供 `ValuePattern` 读当前日期文字；本库字段使用 `nsh_base::button`，当前 NSH 只对输入控件暴露 `ValuePattern`，因此字段文字只通过视觉呈现和调用方样张的 `Selected: ...` 可观察文本核对，UIA 读取不到 `ValuePattern`。`AutomationProperties.Name` 独立覆盖、`Description`、`IsTodayHighlighted` 等属性也未实现。

## 已知限制与偏差

- **复用 CalendarView**：不绘制第二套日历。CalendarView 公开 API 仍没有 `min_date` / `max_date`，范围和内部 `framed` 入口只供本控件使用；没有 `CalendarViewStyle` 自定义模板、`Blackout` 日期、`CalendarViewDayItemChanging`、`FirstDayOfWeek`、`DayOfWeekFormat`、`DisplayMode`、`IsTodayHighlighted` 等独立属性。
- **字段**：只实现模板的 `Top` Header 布局（不支持 `LeftHeader`）、`DescriptionPresenter`、`HeaderTemplate`；没有 `MaxLength`（日期格式由 `DateFormat` 决定）；字段高度固定最小 32 DIP，不随字体大小公式扩展。
- **背景与阴影**：浮层用 `p.surface` 实色代替官方 `AcrylicInAppFillColorDefaultBrush` 的真实 Acrylic + `ControlFillColorInputActive` 叠加；阴影用 `theme_shadow(32)` 近似，不含系统亚克力噪声。高对比度预览的浮层主题底色、强调色和 1 DIP 边框已验证。
- **描边近似**：浮层 1 DIP 描边使用 NSH 主题 `p.border`（CalendarView 既有描边色），没有逐像素匹配 `ControlStrokeColorDefaultBrush` 的深色白色 7% alpha；高对比度取主题 `ink`，并按官方 CalendarView 为 1 DIP 而非通用 FlyoutPresenter 的 2 DIP。
- **日期格式**：Windows 使用原生 `DateTimeFormatter`，支持范围取决于系统模板；macOS 映射和跨平台回退只覆盖常用日期 token，未知 token 被略去而非报错；`DateFormat` 的完整 WinUI 语法未全部单测，输入日期范围限制为公元 1–9999 年。
- **定位**：与官方一样使用窗口化弹出并按显示器可用区域放置，但当前只验证了主显示器/工作区场景；多显示器边缘、负坐标、DPI 切换中移动窗口未验证。近底部翻转通过把本样张窗口移到工作区底部验证（`--near-bottom`），不移动真实光标。
- **平台未验证**：macOS 仅做源码静态检查（Foundation 格式器适配），未交叉编译或运行真实窗口；未用真实系统高对比度主题（仅 `with_high_contrast_preview`）或真实系统减少动效开关（仅主题强制）运行探针；未验证屏幕阅读器完整朗读、IME、触摸和窄窗口长文本的视觉截断。
- **异常输入**：`date` 超出可表示公历范围时夹到 1–9999 年；`min_date > max_date` 时交换；日期格式构造失败回退到内置格式器而不是清空显示。

## 样张

```sh
cargo run --locked -p fluent-nsh-showcase --bin calendar_date_picker
```

独立样张复刻 WinUI Gallery `CalendarDatePicker` 基础页：标题 `Calendar`，占位文字 `Pick a date`，字段宽 300 DIP；右栏提供 `IsEnabled`（不勾选为禁用）、`IsGroupLabelVisible`（默认关）、`IsOutOfScopeEnabled`（默认开）三个复选框，以及 `Selected: none/<ISO>` 与 `Changes: N` 供探针核对回调次数。`--disabled` 让样张启动时禁用，`--near-bottom` 在字段上方增加空白以把字段推到工作区底部附近并验证上方翻转。测试仅使用这个独立样张，不构建、不启动旧 Gallery。

## 验证

- Rust 无窗口单测 `cargo test --locked --lib calendar_date_picker` 覆盖：默认值、占位/标题/自定义日期格式、打开-选日-关闭-清空-再选、日期约束夹取与 `min_date > max_date` 交换、范围外禁用、禁用字段不打开、Escape 关闭、PopupThemeTransition 常量与位移/透明曲线采样。
- Windows 原生探针（不移动真实鼠标、不激活窗口，全部通过 `PostMessageW`、UIA 读取和 `PrintWindow` 窗口截图）：

```sh
python scripts/windows/smoke_calendar_date_picker.py \
  --exe target/debug/calendar_date_picker.exe \
  --out target/probe/calendar-date-picker
```

六个用例：`light`（交互、几何、完整 show/hide 与外部空白点击关闭轨迹、双向中断、键盘、回调次数）、`dark`、`high-contrast-preview`、`reduced-motion`、`disabled`、`near-bottom`。轨迹与截图保存在 `target/probe/calendar-date-picker/<case>/`（本地产物，不入库）。

- 定向反例 `python -m unittest discover -s scripts/windows -p 'test_smoke_calendar_date_picker.py'` 验证错误方向、反向位移、缺少中间位置、缺少 83 ms 延迟、缺少淡入、关闭时移动、关闭无淡出、淡出变亮、关闭开头窗口闪烁（卸载后重建）和淡出中断开都能让断言失败；重复回调由 Rust 单测的精确 `calls=1/2/3` 与样张 `Changes` 探针检查。

实际环境、命令结果、动画时间和未验证项见 [Windows 验证记录](../validation-windows.md)。
