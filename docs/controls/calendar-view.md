# CalendarView

[Learn](https://learn.microsoft.com/windows/apps/develop/ui/controls/calendar-view) · [Gallery](https://github.com/microsoft/WinUI-Gallery/blob/main/WinUIGallery/Samples/CalendarView/CalendarViewPage.xaml) · [模板](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/CommonStyles/CalendarView_themeresources.xaml) · [翻页](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/dxaml/lib/CalendarView_Partial.cpp)

`fluent_calendar_view` 由调用方持有选中日期，默认 Single，重复激活取消，Multiple 逐个切换，None 只浏览。调用方决定是否写回一次完整提案。控件持有当前页与键盘位置。NSH Calendar 的连续区间不能表达离散多选，因此复用原生按压节点、标题按钮和动画值。默认本地今天、周日起、六周、显示月首标签和邻月弱化。标题逐级上钻，年份和月份逐级返回。

[独立样张](../../showcase/src/bin/calendar_view.rs) 固定今天为 2026-12-26。用 `cargo run --locked -p fluent-nsh-showcase --bin calendar_view` 启动。右栏切换月首标签、邻月弱化、选择模式、纪年和语言。切换到 None 时样张清空选择，切回 Single 保留第一项。

网格是一个 Tab 停点，方向键按格或行移动，PageUp / PageDown 翻页，Ctrl + ↑ / ↓ 切换层级，Enter / 空格激活。日期节点公开按钮角色、ISO 日期和选中状态。未实现完整 UIA Grid / Table 模式、滚动惯性、禁选日、密度条或任意日历系统。日期范围为公历 1 至 9999 年，Thai 采用现代佛历年份偏移 543，语言仅切换英文和中文月份、星期。禁用阻止导航和选择。

## 动效

|触发|上游|实现与观测|
|---|---|---|
|进入、离开、按下、松开日期或切换选中|状态画刷|即时改变边线和填充，观察边缘色|
|切换层级|旧层 150 ms 退出，新层 350 ms 从 1.29 或 0.84 缩放至 1 并淡入，标题 167 ms|保留入场，旧层即时卸载，观察中心与边缘、标题透明度|
|前后翻页|ScrollViewer 动画|以短距离垂直入场近似，检查方向和归零|

动画不延迟提交。新导航替换旧动画，减少动效直接到终态。
