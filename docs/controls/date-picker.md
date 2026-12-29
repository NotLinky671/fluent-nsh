# DatePicker

[Learn](https://learn.microsoft.com/windows/apps/design/controls/date-picker) · [Gallery](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/DatePicker/DatePickerPage.xaml) · [WinUI DatePicker 源码](https://github.com/microsoft/microsoft-ui-xaml/tree/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/DatePicker) · [LoopingSelector](https://github.com/microsoft/microsoft-ui-xaml/tree/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/LoopingSelector)

`fluent_date_picker` 是 WinUI `DatePicker` 的三列日期字段：字段显示已提交日期或本地化的日/月/年占位文字；点击后打开居中覆盖字段的浮层，用三个循环选择器预览日期。点击 Accept 或按 Enter/Space/Alt+↑/Alt+↓ 提交预览并关闭；Dismiss、Escape 或点击浮层外丢弃预览。调用方持有日期，`change` 只是提案。

源码在 [`src/controls/date_picker.rs`](../../src/controls/date_picker.rs)，字段、浮层、循环选择器和过渡数学在共享模块 [`src/controls/picker.rs`](../../src/controls/picker.rs)（共享部件可供其他选择器复用）。单测在 [`src/controls/date_picker/tests.rs`](../../src/controls/date_picker/tests.rs) 与 [`src/controls/picker/tests.rs`](../../src/controls/picker/tests.rs)，独立样张在 [`showcase/src/bin/date_picker.rs`](../../showcase/src/bin/date_picker.rs)，原生探针在 [`scripts/windows/smoke_date_picker.py`](../../scripts/windows/smoke_date_picker.py) 与[反例测试](../../scripts/windows/test_smoke_date_picker.py)。实测记录见 [Windows 验证记录](../validation-windows.md)。

## 入口与参数

### `fluent_date_picker`

```rust
fluent_date_picker(
    date: impl Into<Prop<Option<CalendarDate>>>,
    settings: DatePickerSettings,
    change: impl Fn(Option<CalendarDate>) + 'static,
) -> impl IntoElement
```

### `fluent_date_picker_with_open`

```rust
fluent_date_picker_with_open(
    date: impl Into<Prop<Option<CalendarDate>>>,
    settings: DatePickerSettings,
    open: impl Into<Prop<Option<bool>>>,
    default_open: bool,
    on_open_change: impl Fn(bool) + 'static,
    change: impl Fn(Option<CalendarDate>) + 'static,
) -> impl IntoElement
```

`open` 是受控开合值；`None` 时组件在本地应用请求，`Some(open)` 以调用方为准。`default_open` 只初始化非受控开合状态，`on_open_change` 在拟改变开合时收到请求。非受控入口等价于 `open = None`、`default_open = false`、空 `on_open_change`。

### `DatePickerSettings`

| 字段 | 类型 / 默认值 | 对应 WinUI 属性与说明 |
| --- | --- | --- |
| `header` | `Prop<Option<SharedString>>`，`None` | `Header`。字段上方标题（14/20，下边距 4 DIP），同时作为字段可访问名称；`None` 隐藏标题行。 |
| `day_visible` | `Prop<bool>`，`true` | `DayVisible`。隐藏时字段与浮层都省略日列及其分隔线。 |
| `month_visible` | `Prop<bool>`，`true` | `MonthVisible`。 |
| `year_visible` | `Prop<bool>`，`true` | `YearVisible`。 |
| `day_format` | `Prop<SharedString>`，`"day"` | `DayFormat`。WinUI 日期时间模板，例如 `"{day.integer(2)}"`。 |
| `month_format` | `Prop<SharedString>`，`"{month.full}"` | `MonthFormat`。 |
| `year_format` | `Prop<SharedString>`，`"{year.full}"` | `YearFormat`。 |
| `language` | `Prop<CalendarLanguage>`，`English` | 字段顺序、占位/列名、月份/年标签的语言。`System` 读取系统偏好，`Tag(...)` 传 BCP 47 标签。 |
| `identifier` | `Prop<CalendarIdentifier>`，`Gregorian` | 浮层使用历法；公开日期键仍是公历。 |
| `today` | `CalendarDate`，构造时本地当天 | 默认年份范围的锚点，也是无选中日期时的浮层预览。按值读取一次。 |
| `min_year` | `Prop<Option<CalendarDate>>`，`None` | `MinYear`。`None` 为 `today` 减 100 个公历年（按目标历法换算并夹取日期，限制在公元 1–9999 年）。 |
| `max_year` | `Prop<Option<CalendarDate>>`，`None` | `MaxYear`。`None` 为 `today` 加 100 个公历年。 |
| `disabled` | `Prop<bool>`，`false` | `IsEnabled` 的反向表示。禁用时字段不可悬停/按下/打开。 |

带链式构造器：`.new()`, `.header(...)`, `.day_visible(...)`, `.month_visible(...)`, `.year_visible(...)`, `.day_format(...)`, `.month_format(...)`, `.year_format(...)`, `.language(...)`, `.identifier(...)`, `.today(...)`, `.min_year(...)`, `.max_year(...)`, `.year_range(min, max)`, `.disabled(...)`。

### 值与回调语义

- `date` 由调用方持有；`change` 是提案。浮层内修改只写预览信号，点击 Accept（或选择器内 Enter/Space/Alt+↑/Alt+↓）才调用 `change(Some(preview))` 并请求关闭；若预览等于已提交日期则不重复回调。
- 点击 Dismiss、按 Escape、点击浮层外都丢弃预览并请求关闭，不触发 `change`。关闭动画期间浮层保留最后预览，避免选择器在淡出时回跳；下一次打开时从已提交日期重新建立预览。关闭淡出结束后才卸载浮层。
- 有选中日期时字段显示该日期；无选中日期时显示按语言本地化的占位文字（英文 `day` / `month` / `year`，中文 `日` / `月` / `年`）。浮层预览从已提交日期开始；无选中日期时从 `today` 开始。
- 年份范围按目标历法的自然年扩展到 `min_year` 所在年的第一天和 `max_year` 所在年的最后一天；日期夹取到有效范围。`min_year > max_year` 时范围无效：选择器列表为空、字段仍显示提交值（夹到 1–9999 年），Accept 只关闭不回调。
- 提交值在构造或响应式变化时若越界，`effect` 会把夹取后的值作为一次 `change` 回传。浮层内切换月份或年份时保留当前日号并夹到目标月长度；日/月选择器循环，年选择器不循环。
- 隐藏部分字段时只保留可见列和它们之间的 1 DIP 分隔线；列顺序由 `Calendar::date_order()` 决定（例如 en-US 月/日/年，zh-CN 年/月/日；RTL 模式按 WinUI 反转显示顺序）。
- 字段的可访问值文本为 `Calendar::format(date, Some("day month.full year"))`，无选中日期时为空串。

## 样式与几何

| 项 | 值 | 依据 |
| --- | --- | --- |
| 字段宽度 | 最小 296 DIP，最大 456 DIP；样张宽 300 DIP | WinUI `DatePicker` 模板 `MinWidth=296`、`MaxWidth=456`。 |
| 字段高度 / 圆角 / 描边 | 32 DIP 高，圆角 4 DIP，四边 1 DIP 描边 | 模板 `MinHeight=32`、`ControlCornerRadius`、`ControlStrokeColorDefaultBrush`。 |
| 标题 | 14 DIP / 20 DIP 行高，下边距 4 DIP；常规 `ink`，禁用 `disabled_text` | 模板 `HeaderContentPresenter` 与 `DatePickerTopHeaderMargin`。 |
| 字段列 | 日 78*、月 132*、年 78*，列间 1 DIP 分隔线（`p.border`；浮层 `p.section_border`，高对比度 `ink`） | 模板三列星号宽度；分隔线宽度按项目要求取 1 DIP，与 TimePicker 一致。 |
| 字段文字 | 14 DIP / 20 DIP；日/年居中（上下内边距 3/6），月左对齐（左 10、上下 3/6） | 模板 `DayTextBlock` / `MonthTextBlock` / `YearTextBlock` 对齐与内边距。 |
| 字段状态颜色 | 占位/普通文字 `muted`（占位）或 `ink`；禁用 `disabled_text`；高对比度 `ink` | 模板 `TextFillColorSecondary` / `TextFillColorPrimary` / `TextFillColorDisabled`。 |
| 字段焦点环 | 外扩 4 DIP、粗 2 DIP、圆角 7 DIP、颜色 `focus`，只在 `focus-visible` 显示 | 复用共享字段交互样式；不改变字段尺寸。 |
| 浮层尺寸 / 圆角 / 描边 | 宽 = 字段宽，高 398 DIP，圆角 4 DIP，1 DIP 描边（常规 `p.border`，高对比度 `ink`），背景 `p.surface`，32 DIP 阴影 | `DatePickerFlyoutPresenter` 高度 398、`OverlayCornerRadius=4`、模板 `FlyoutPresenter` 1 DIP 边框。 |
| 浮层位置 | 高亮行中心对齐字段中心：未夹取时浮层顶边在字段顶边上方 162.5 DIP（浮层中心在字段中心下方 20.5 DIP）；NSH `Placement::Top`、`offset(-235.5)`、`margin(4)` | WinUI `PlaceFlyoutForDateTimePickerImpl` 与 `DateTimePickerFlyoutHelper::CalculatePlacementPosition`；`Top` + 负 offset 在 NSH 中表示目标在字段上方 162.5 DIP。 |
| 浮层内部 | 1 DIP 边框内 355 DIP 主机区 + 41 DIP Accept/Dismiss 行；高亮行 40 DIP、左右各 4 DIP、圆角 4 DIP，位于主机区顶部 157.5 DIP（含边框 158.5–198.5 DIP） | `DatePickerFlyoutPresenter` 模板：`AcceptButton` 行 41 DIP、`LoopingSelector` 高亮行 40 DIP 与 `HostHeight=355` 居中。 |
| 选择器项 | 项高 40 DIP，左右/上下外边距 4/2 DIP，圆角 4 DIP；选中项背景 `subtle_fill_hover`（高对比度 `action`），选中文字 `on_accent`（高对比度 `action_text`） | `LoopingSelectorItem` 模板与 `DefaultSelectedBackground` / `SelectedForeground`。 |
| 上下箭头 | 每列顶部/底部悬停时显示 8 DIP `chevron_up` / `chevron_down`，按钮高 34 DIP；按下缩放 0.875；背景 `surface`，前景 `muted` → `ink` | `LoopingSelectorUpButton` / `LoopingSelectorDownButton` 模板与 `Pressed` 缩放。 |
| Accept / Dismiss 按钮 | 高 33 DIP；DatePicker 中 Accept 外边距 (左 4, 右 2)、Dismiss (左 2, 右 4)；透明底、圆角 4 DIP、无边框（高对比度 1 DIP `ink`）；图标 16 DIP，悬停 `subtle_fill_hover`，按下 `subtle_fill_pressed` | `DatePickerFlyoutAcceptButton` / `DatePickerFlyoutDismissButton` 模板与 `DateTimePickerFlyoutButton` 样式。 |

## 状态矩阵

字段与浮层按钮的状态颜色为即时切换，模板没有 `BrushTransition` 或 Storyboard；只有浮层开合使用 `PickerFlyoutThemeTransition`。

| 状态 | 字段背景 | 字段描边 | 文字 | 浮层 |
| --- | --- | --- | --- | --- |
| Normal | `control_fill` | 上/左右 `CONTROL_EDGE`，底 `CONTROL_EDGE_STRONG` | 占位 `muted`，已选 `ink` | 关闭 |
| PointerOver | `control_fill_hover` | 同 Normal | 同 Normal | 若已打开保持打开 |
| Pressed | `control_fill_pressed` | 四边 `p.border` | 同 Normal | 若已打开保持打开 |
| Disabled | `control_fill_disabled`（高对比度 `surface`） | 四边 `p.border`（高对比度 `disabled_text`） | `disabled_text` | 阻止打开 |
| HighContrast 预览 | 主题底色 | `ink`；悬停/按下 `action` | `ink`；悬停/按下 `action` | `surface`、1 DIP `ink` 边框，高亮行 `action` |

浮层内按钮：常规主题悬停 `subtle_fill_hover`、按下 `subtle_fill_pressed`、前景保持 `ink`；高对比度悬停 `action_text` 背景 + `action` 前景、按下 `surface` 背景 + `action` 前景。选择器列获焦时仅显示 NSH 焦点环，不改变选中行。

## 交互、键盘与辅助技术

- 字段是 NSH 原生按钮：Tab 可聚焦；点击、`Enter`、`Space`、`Alt+↑`/`Alt+↓` 打开/关闭；禁用时不可聚焦/不可打开。UIA 暴露 Button 角色、名称（取 `Header`）、`has_popup`、`Expanded/Collapsed` 与禁用状态，以及 `AccessibilityValue` 文本。
- 打开后焦点移到第一个可见列；列是 UIA `List`，每项是 `ListItem`，选中项带 `selected` 状态。关闭后焦点返回字段。
- 列内键盘：`↑`/`↓` 步进 1 项，`PageUp`/`PageDown` 步进 4 项，`Home`/`End` 跳到首/末项，`←`/`→` 在可见列间移动焦点（RTL 时按视觉顺序反转），`Enter`/`Space`/`Alt+↑`/`Alt+↓` 接受并关闭。日/月列循环，年列不循环；修改立即更新预览但不提交。
- 鼠标滚轮在列上步进 1 项；上下拖动在松手时按 `round(dy / 40)` 步进；点击列中其他项直接选中；指针移入列时显示上下箭头按钮。选择器选中项切换使用 250 ms `cubic-bezier(0,0,0,1)` 的纵向滚动。
- 浮层打开时 `pointer_events` 为 Auto，关闭淡出时为 None，避免淡出期间拦截输入；装饰节点与不可见文本标记为无障碍隐藏。

## 动效

### PickerFlyoutThemeTransition

WinUI `DatePicker` 的浮层使用 `PickerFlyoutThemeTransition`（不是 CalendarDatePicker 的 `PopupThemeTransition`）：只裁剪浮层内容，不缩放内容本身。打开 250 ms，关闭 167 ms，透明度在关闭前 84 ms 保持不变、随后 83 ms 线性淡出。裁剪矩形以字段中心（`OffsetFromCenter = fieldCenter − flyoutCenter`）为中心按浮层高度缩放：打开从 50% 裁剪带扩展到完整浮层，关闭从完整浮层收缩到 15% 裁剪带。默认未夹取位置 `OffsetFromCenter = -20.5` DIP（字段中心在浮层中心上方 20.5 DIP）。

| 触发 / 起态 → 终态 | 层与属性、起止值、轴心或裁剪 | 延迟、时长、曲线 / 关键帧 | 中断策略、减少动效终态 | 上游依据、实现差异、观测量 |
| --- | --- | --- | --- | --- |
| 字段激活，关闭 → 打开 | 仅浮层裁剪：`scale` 从 `closed_clip_scale(offset, 398, 0.50)` 到 `2 × (0.5 + |offset| / 398)`，裁剪带围绕字段中心纵向扩展；透明度始终 1；浮层内容不缩放、不位移 | 250 ms，`cubic-bezier(0,0,0,1)`（求解 `x=t³, y=3t²−2t³`）；动画在 `on_position` 取得实际放置后启动 | 关闭淡出途中再次打开：从当前裁剪比例与透明度接续打开；打开途中关闭：从当前裁剪比例反向收缩；减少动效时直接到完整浮层并跳过裁剪 | 上游 `ThemeAnimations.cpp` 的 `SplitOpen`、`PickerFlyoutThemeTransition`（`s_OpenDuration=250`、`s_ClosedRatio=0.50`）与 `DateTimePickerFlyoutHelper::CalculatePlacementPosition`。未夹取时初始 scale 0.5、最终 1.1030151，裁剪顶/底内缩 79/120 DIP → −41/0 DIP。探针 `light` 实测首可见 90.1 ms、裁剪高 300 px（200 DIP）→ 597 px（398 DIP），裁剪变化 230.7 ms，最后一次变化在 320.8 ms；近底部夹取时 `OffsetFromCenter` 变为 +163 DIP，首可见裁剪带贴浮层底边（顶边 199 DIP），最终 scale 1.8190955。 |
| 字段激活，打开 → 关闭（Dismiss / Escape / 外部点击 / Accept） | 仅浮层裁剪：`scale` 从当前值收缩到 `closed_clip_scale(offset, 398, 0.15)`；透明度前 84 ms 保持当前值，之后线性到 0；阴影随透明度淡出；不位移 | 裁剪 167 ms，`cubic-bezier(0,0,0,1)`；透明度 83 ms 线性，延迟 84 ms | 从当前裁剪比例与透明度开始；卸载只在淡出完成后；减少动效时直接卸载（保留焦点回焦） | 上游 `SplitClose`（`s_CloseDuration=167`、`s_ClosedRatio=0.15`、`s_OpacityChangeDuration=83`、`s_OpacityChangeBeginTime=84`）。未夹取时关闭终态 scale 0.15，裁剪顶/底内缩 148.65/189.65 DIP。探针 `light` 实测关闭保持挂载、首帧 597 px → 末帧 92 px（约 15%），裁剪 177.6 ms，透明保持到 104.6 ms 后淡出 87.1 ms，最后可见后 10.4 ms 卸载；`outside-hide` 同样通过。 |
| 打开途中再次点击字段（打开 → 关闭） | 裁剪从当前比例向 15% 收缩；透明度从当前值保持后淡出 | 同关闭 167 ms / 83 ms 延迟 84 ms | 旧打开任务被代号取消；关闭结束后保持关闭，不重新挂载 | 探针 `interrupt_show` 在打开首帧后立即 Escape：弹窗保持挂载并收缩淡出，结束后 0.45 s 内无重挂载，日期与回调次数不变。 |
| 关闭淡出途中再次激活（关闭 → 打开） | 裁剪从当前比例向完整浮层展开；透明度从当前值直接到 1（重新打开不再延迟） | 打开 250 ms，同曲线 | 取消旧关闭完成任务；保持同一挂载窗口，不因旧任务卸载；减少动效时直接到终态 | 探针 `interrupt_hide` 在 Dismiss 淡出途中再次点击字段：裁剪与透明度回升，弹窗保持打开、`Expanded`，日期未变。 |
| 列选中项变化（键盘/滚轮/拖动/点击） | 列内容纵向平移，选中项移到高亮行 | 250 ms，`cubic-bezier(0,0,0,1)`；`Home`/`End` 与数据长度变化直接跳转 | 新步进从实时位置继续；减少动效时直接落到终态 | `LoopingSelector` 的 `ScrollToItem` 时长与曲线；共享 `looping_selector` 用三份副本实现循环回绕。 |
| 上下箭头按下 | 按钮内容缩放 1 → 0.875 | 即时按下状态；模板 `Pressed` 视觉状态 | 松开或移出恢复 1 | `LoopingSelectorUpButton` / `DownButton` 模板；探针检查悬停可见与按下尺寸。 |
| 字段/按钮状态变化 | 背景、描边、文字颜色 | 0 ms，离散切换 | 无动画；减少动效时相同 | 模板 `DiscreteObjectKeyFrame`；探针核对状态结果，不误记为过渡。 |

### 实现要点与容差

- `PickerMotion` 持有裁剪比例、透明度和代号。打开动画在 `overlay.on_position` 中取得实际放置后的 `OverlayPosition.bounds`，结合字段的 `watch_measure` 页面坐标计算真实 `OffsetFromCenter = fieldCenter − flyoutCenter`，再启动动画：普通位置为 −20.5 DIP，近底部被夹取回工作区时为正值（实测 +163 DIP），因此近底部打开从底边裁剪带向上展开、关闭收缩到底边，与官方按实际偏移计算一致。`PickerFrame::clip()` 只改内层内容层的 `clip_path`，外层窗口边界与阴影不动。
- 浮层挂载由 `mounted` 信号控制，关闭淡出完成、减少动效关闭提交或减少动效切换完成时才卸载；整个关闭轨迹保持同一弹窗窗口，不重建。`closing` 期间 `pointer_events` 为 None。Dismiss/Escape/外部点击在关闭淡出期间保留最后预览，选择器不会在淡出中滚回已提交日期；下一次打开时再从已提交日期建立预览。
- 减少动效：打开直接 `OPEN_END`（不裁剪、透明度 1），关闭直接卸载并回焦；打开/关闭途中切换到减少动效会立即停止动画并落到对应终态。探针 `reduced-motion` 实测打开首可见即完整 597 px 高、无中间裁剪高度；关闭无淡出帧。
- 探针使用 `PostMessageW` 发送点击/键盘、`PrintWindow` 抓帧、UIA 仅在交互之间读取状态，不移动真实鼠标、不激活窗口。时间以点击前的 `perf_counter` 为起点，受窗口创建、采样线程和 150% DPI 取整影响：
  - 打开首可见延迟约 82–90 ms（含窗口创建与首帧调度），裁剪高度从约 50% 增长到 100%，`check_show` 要求高度单调不减、至少 3 个不同高度、首帧 ≤65%、末帧等于全高、顶边不降/底边不升、全程不透明、变化时长 90–450 ms。
  - 关闭 `check_hide` 要求窗口始终连续挂载、高度单调不增、至少 3 个不同高度、首帧全高、末帧 ≤22%、顶边不降/底边不升、透明度不升且至少保持 40 ms 后才开始淡出、有中间透明度帧、淡出 30–260 ms、淡出开始后 ≤350 ms 卸载、裁剪变化 50–350 ms。
  - 近底部 `near-bottom` 额外验证浮层底边夹在工作区底部上方 4 DIP、水平仍居中，且首可见裁剪带顶边 ≥150 DIP、底边贴浮层底边，证明裁剪中心随实际字段位置移动。

## 已知限制与偏差

- **未实现属性**：没有 `MinYear` / `MaxYear` 之外的日期禁用、`DayFormat`/`MonthFormat`/`YearFormat` 的完整 WinUI 模板语法（Windows 原生 `DateTimeFormatter` 支持的范围见[全球化模块](../../src/globalization/mod.rs)，macOS/回退仅覆盖常用 token）、`HeaderTemplate`、`Description`、`SelectedDateFormat`、`DayOfWeekFormat`、`CalendarIdentifier` 的全部历法显示细节（公开值仍为公历）。
- **字段宽度与字体**：固定最小 296 / 最大 456 DIP，文字 14/20 不随系统文字大小缩放；长文本截断，不扩高。
- **浮层背景**：使用 `p.surface` 实色近似官方 Acrylic；阴影使用主题 32 DIP 近似，不含系统噪声。
- **近底部/边缘定位**：NSH 浮层按工作区安全区夹取（4 DIP 外边距），水平居中；多显示器、负坐标与 DPI 切换中移动未验证。官方窗口化弹出按显示器可用区域定位，NSH 以工作区与客户区交集计算。
- **无障碍**：字段是 NSH 按钮，不暴露官方 `ValuePattern`；列与 Accept/Dismiss 的 UIA 角色、名称、选中/展开状态已验证。未验证屏幕阅读器完整朗读、IME、触摸与真实系统高对比度/减少动效开关（仅主题预览/强制）。
- **macOS**：`globalization` 的时钟/日期格式适配仅做源码静态检查，未交叉编译或运行真实窗口。

## 样张

```sh
cargo run --locked -p fluent-nsh-showcase --bin date_picker
```

独立样张复刻 WinUI Gallery `DatePicker` 基础页：标题 `Date`，字段宽 300 DIP；右侧提供 `IsEnabled` 复选框（勾选为禁用）、`Selected: none/<ISO>` 与 `Changes: N` 输出。`--disabled` 让样张启动时禁用；`--near-bottom` 在字段上方增加空白，把字段推到工作区底部附近以验证夹取与动态裁剪中心。测试只使用独立样张，不构建、不启动旧 Gallery。

## 验证

- Rust 无窗口单测 `cargo test --locked --lib date_picker` 与 `picker` 覆盖：默认值与 ±100 年范围、空字段占位与标题、打开预览/Accept 提交/Dismiss 与 Escape 丢弃、月/年变化夹取日号、键盘步进与列焦点移动、隐藏字段重排、中文列顺序与占位、禁用不打开、越界回传夹取、无效年份范围、PickerFlyoutThemeTransition 常量/裁剪矩形/曲线/夹取偏移与共享运动重定向。
- Windows 原生探针（不占用鼠标和窗口，全部 `PostMessageW` + UIA + `PrintWindow`）：

```sh
python scripts/windows/smoke_date_picker.py \
  --exe target/debug/date_picker.exe \
  --out target/date_picker-smoke
```

六个用例：`light`（打开/关闭轨迹、几何、交互、Accept/Dismiss/Escape/外部点击、键盘循环与列移动、双向中断）、`dark`、`high-contrast-preview`、`reduced-motion`、`disabled`、`near-bottom`。轨迹与截图保存在 `target/date_picker-smoke/<case>/`（本地产物，不入库）。

- 定向反例 `python -m unittest discover -s scripts/windows -p 'test_smoke_date_picker.py'` 验证裁剪高度倒退、顶边下移、底边上移、打开淡入、缺少中间高度、起始过高、未到全高、时长过快/过慢、关闭裁剪上升/反向、未收缩到 15%、透明度上升、缺少 84 ms 保持、缺少中间透明度、淡出过快、淡出中消失、窗口闪烁、淡出后滞留和未卸载都会使断言失败。

实际环境、命令结果、动画时间与未验证项见 [Windows 验证记录](../validation-windows.md)。
