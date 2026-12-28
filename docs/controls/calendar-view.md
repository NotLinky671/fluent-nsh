# CalendarView

[Learn](https://learn.microsoft.com/windows/apps/develop/ui/controls/calendar-view) · [Gallery](https://github.com/microsoft/WinUI-Gallery/blob/main/WinUIGallery/Samples/CalendarView/CalendarViewPage.xaml) · [模板](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/CommonStyles/CalendarView_themeresources.xaml) · [翻页](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/dxaml/lib/CalendarView_Partial.cpp)

`fluent_calendar_view` 由调用方持有选中日期，默认 Single，重复激活取消，Multiple 逐个切换，None 只浏览。调用方决定是否写回一次完整提案。控件持有当前页与键盘位置。NSH Calendar 的连续区间不能表达离散多选，因此复用原生按压节点、标题按钮和动画值。默认本地今天、美式英语、公历、六周、显示月首标签和邻月弱化。标题逐级上钻，年份和月份逐级返回。

[独立样张](../../showcase/src/bin/calendar_view.rs) 启动时读取系统本地日期，显示当天所在月份，初始选择为空。今天用直径 38 DIP 的实心圆标记，选中后在同一直径内显示圆环。跨午夜保持打开时不会自动刷新。用 `cargo run --locked -p fluent-nsh-showcase --bin calendar_view` 启动。右栏切换月首标签、邻月弱化、选择模式、纪年和语言。切换到 None 时样张清空选择，切回 Single 保留第一项。

网格是一个 Tab 停点，方向键按格或行移动，PageUp / PageDown 翻页，Ctrl + ↑ / ↓ 切换层级，Enter / 空格激活。日期节点公开按钮角色、ISO 日期和选中状态。未实现完整 UIA Grid / Table 模式、滚动惯性、禁选日、密度条或任意日历系统。禁用阻止导航和选择。

## 语言和历法

`CalendarViewSettings::language` 默认保留 `CalendarLanguage::English`。选择 `System` 读取系统偏好，或传入 `CalendarLanguage::Tag("fr-FR")` 等 BCP 47 标签。样张右栏提供 20 个语言区域选项和 System。切换时重新读取星期名称、一周起点、月份、年份和日期数字。数字字形和缩写取决于平台。切换语言不会自动切换历法。系统偏好在创建格式器时读取，运行中不监听系统设置变化。

`identifier` 可选 Gregorian、Thai、Hebrew、Hijri、Persian、UmAlQura。[共享模块](../../src/globalization/mod.rs) 使用 Windows.Globalization 和 Windows NLS，macOS 使用 Foundation。两端以 UTC 正午转换公历日期，今天仍以本地时区为准。选择、回调和无障碍日期键保持公历。控件按目标历法计算月初和年初，希伯来闰年可显示 13 个月。日期输入范围为公历 1 至 9999 年，系统历法可能有更窄的有效范围。平台无法构造格式器时尝试系统语言，无法表示的日期退回公历或泰历年份偏移。伊斯兰历的具体日期可能随操作系统而异。

当前仍按从左到右排布，年代范围使用西文数字，导航按钮的无障碍名称保留英文。新增枚举成员会影响外部穷举匹配。

## 网格与状态

日期页为 7 × 6，月和年选择页为 4 × 4，保留相邻范围的项目。月份按年份和月份共同匹配今天，年份按年匹配。十年视图保留原生历法支持边界处不足一整年的年份。点击跨界年份时直接定位到该格对应的公历日期，同一历法内仍尽量保留月日。年代页按参考图的列对齐方式连续排布，2020 - 2029 页从 2018 开始，到 2033 结束。标题左对齐，中文标题的“年”“月”用常规字重，数字和英文星期使用 SemiBold。导航用仓库 Fluent System Icons 的 `caret_up` 和 `caret_down`（12 Filled）替代模板的 EDDB / EDDC。按模板间距和参考图，按钮采用 32 × 34 DIP，间隔 6 DIP、右侧留 7 DIP。12 Filled 图标的路径占画布宽度的一半，用 16 DIP 画布得到约 8 DIP 的可见宽度。

圆形模板设置 `CalendarItemBorderThickness=1`。[CalendarViewBaseItemChrome](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/core/core/elements/CalendarViewBaseItemChrome.cpp) 的 `TodaySelectedInnerBorderThickness` 为 2 DIP。今天被选中时画强调色外沿和白色内环，38、36、32 DIP 三个圆在同一张 NSH Canvas 上以 (19, 19) DIP 为圆心绘制，避免嵌套视图在分数缩放下分别对齐像素。外沿厚 1 DIP，在 150% 缩放下为 1.5 物理像素。悬停和按下只改变最内层的填充。当前月和当前年用无描边圆形。焦点环由网格的 `focus-visible` 控制，指针点击不额外描边。普通项目悬停用次级弱填充，已选日期保留强调色细线。高对比度沿用主题画刷。

## 动效

|触发|上游|实现与观测|
|---|---|---|
|进入、离开、按下、松开日期或切换选中|状态画刷|即时改变边线和填充，观察边缘色|
|切换层级|旧层 150 ms 退出，新层 350 ms 从 1.29 或 0.84 缩放至 1 并淡入，标题 167 ms|保留入场，旧层即时卸载，观察中心与边缘、标题透明度|
|前后翻页|`ScrollToDateWithAnimation` 以目标和首个可见项目的行差乘行高，交给 `ChangeViewWithOptionalAnimation`|星期栏固定。裁剪区内连续排布新旧两页覆盖的行，按实际行差平移到零。系统 Direct Manipulation 的曲线和时长无法从调用点确定，采用 300 ms、`cubic-bezier(0.4,0,0.2,1)` 近似。标题和范围颜色即刻更新。|

动画不延迟提交。快速翻页时在当前位移上叠加新行差，旧任务不能清除新行。所有翻页路径合计最多额外挂载 12 行。连续按键累计超限时从上个目标重新开始。单次行差超限、页锚点或首格跨越原生历法与回退日期的边界时，取消正在进行的平移，清空额外行并直接显示目标页。减少动效直接到终态。
