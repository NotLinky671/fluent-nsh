# 子系统导航

通用要求见[工程规范](../code-standards.md)，公开能力与限制见[项目说明](../../README.zh-CN.md)。按任务选择入口并核对当前代码与测试。

## 共享能力索引

按行为查找，不按外观强行合并。先检查可见性、调用方及其测试；内部辅助不是新的公开 API。

| 需求 | 优先检查 | 复用边界 |
| --- | --- | --- |
| 主题、减少动效、材质 | [主题](../../src/theme.rs)、[材质](../../src/material.rs) | 减少动效、关闭透明效果、高对比度分别处理，不互相代替 |
| 按钮外壳与填充 | [按钮](../../src/controls/button.rs)、[重复按钮](../../src/controls/button/repeat.rs) | 复用外观不代表复用按下即重复的计时规则 |
| 焦点与键盘 | [交互](../../src/controls/interaction.rs)、[切换输入](../../src/controls/toggle_input.rs) | 按键识别不决定提交时机；松键切换不适用于所有按钮 |
| 箭头与选中条 | [箭头](../../src/controls/drop_down_chevron.rs)、[选中条](../../src/controls/selection_pill.rs) | 图标、轨迹和几何参数可分别复用，不接管调用方的选中状态 |
| 菜单开合与定位 | [状态](../../src/controls/menu_state.rs)、[锚定菜单](../../src/controls/menu.rs) | 只用于菜单语义；不套用到 Dialog、只选下拉或建议框 |
| 非对称动画与中断 | [复选框](../../src/controls/checkbox.rs)、[开关](../../src/controls/toggle_switch.rs) | 参考路径与拖动处理，不照搬时长或中断策略；先查[动效依据](../winui-style-guide.md#动效核对方法) |

## 子系统与验证入口

| 职责 | 源码与验证 |
| --- | --- |
| 应用启动、主题及窗口 | [根清单](../../Cargo.toml)固定 NSH 版本。[主题 API](../../src/theme.rs)绑定应用外观并提供配色。[窗口 API](../../src/window.rs)封装 Windows 和 AppKit 启动、标题栏、材质与回退。[Showcase 独立样张](../../showcase/src/bin)使用公开 API。 |
| 导航与材质 | [NavigationView](../../src/navigation_view.rs)实现通用侧栏、展开收起、三档布局、搜索及返回交互。内容区在停靠和紧凑图标栏布局从圆角边框内沿起填充，描边直接叠在窗口底色上。浮动侧栏与下拉菜单使用 [共享窗口内 Acrylic](../../src/material.rs) 模糊窗口内内容并叠加着色和细颗粒，系统关闭透明效果和高对比度时各用相应实色。 |
| 控件内部共享规则 | [焦点环与激活键](../../src/controls/interaction.rs)只提供样式和按键识别，捕获、重复、取消与提交仍由各控件处理。ComboBox 与 AutoSuggestBox 共用[选中条的几何和按压参数](../../src/controls/selection_pill.rs)，各自决定哪行显示、何时收起。两个辅助模块均为 `controls` 私有。 |
| 链接、行内开关与选择控件 | [公开入口](../../src/controls.rs)重导出[超链接](../../src/controls/hyperlink.rs)、[行内开关](../../src/controls/switch.rs)、[复选框](../../src/controls/checkbox.rs)和[单选项与组](../../src/controls/radio.rs)。行内开关使用 NSH Switch，不走 [ToggleSwitch](../../src/controls/toggle_switch.rs) 的拖动路径。内置单选布局是单选模块的私有子模块，直接读取选项，不对外开放字段。 |
| Button | [按钮外壳](../../src/controls/button.rs)为常规主题的 Accent 单独叠绘描边，填充铺到外沿，只有填充色过渡。见[参数与状态矩阵](../controls/button.md)和[独立像素探针](../../scripts/windows/smoke_button_specimen.py)。 |
| RepeatButton | [RepeatButton](../controls/repeat-button.md) 复用 Button 样式，在[单个原生按钮节点](../../src/controls/button/repeat.rs)跟踪启动重复的输入；指针移出、键盘失焦或禁用取消任务，UIA Invoke 单次激活。可用[独立探针](../../scripts/windows/smoke_repeat_button.py)验证。 |
| ToggleButton | [ToggleButton](../controls/toggle-button.md)的[原生外壳](../../src/controls/button/toggle.rs)用 NSH `toggle` 承载按压状态，与 ToggleSwitch 共用[松键提交逻辑](../../src/controls/toggle_input.rs)，未选中复用标准按钮令牌、选中复用强调按钮令牌，填充画到 1 DIP 外边框以贴合 WinUI 的 `OuterBorderEdge`，经 UI Automation 暴露 `TogglePattern`，可用[独立探针](../../scripts/windows/smoke_toggle_button_specimen.py)验证。 |
| 组件样式与受控状态 | [共享菜单](../../src/controls/menu.rs)、[下拉触发器](../../src/controls/drop_down_button.rs)、[表单](../../src/form.rs)、[输入](../../src/text_input.rs)。[DropDownButton](../controls/drop-down-button.md)复用 Button 外壳，Fluent 提供受控开合和轻关闭，宿主覆盖层绘制磨砂背板与阴影，NSH 独立弹窗绘制描边、菜单项并处理键盘导航，两层共用入场位移与退场时长；越过宿主边缘时由弹窗绘制整块实色，可用[独立探针](../../scripts/windows/smoke_drop_down_button.py)验证。[HyperlinkButton](../controls/hyperlink-button.md)使用带超链接角色的 NSH 原生可按压视图提供焦点、指针和无障碍动作。Fluent 捕获 Return／Space，在松键时激活一次，并在执行回调及打开唯一目标前检查当前禁用状态，可用[独立探针](../../scripts/windows/smoke_hyperlink.py)验证。[CheckBox](../controls/checkbox.md)用 20 DIP 标记框与三态受控状态，勾的描边按 Lottie 的 `trim` 画入与抹除，可用[独立探针](../../scripts/windows/smoke_checkbox_specimen.py)验证。[ToggleSwitch](../controls/toggle-switch.md)按 WinUI 模板画 40×20 轨道与 12 DIP 圆点，保留 `Header` / `OnContent` / `OffContent` 结构，轨道双层交叉淡入；NSH responder 捕获横向拖动，Fluent 仅在松手达到中点时提议切换，可用[独立探针](../../scripts/windows/smoke_toggle_switch_specimen.py)验证。[RadioButton](../controls/radio-button.md)用 20 DIP 圆环与 12 DIP 内点，选中态换成强调色圆盘，点在悬停长到 14、按下缩到 10；`fluent_radio_buttons`／`fluent_radio_buttons_row` 用[原生 NSH 节点与组焦点规则](../../src/controls/radio/group_layout.rs)提供标题、单列／横排、单个 Tab 停点和不循环的方向键导航；自定义布局保留 NSH 原生 `fluent_radio_group` 行为。[独立样张](../../showcase/src/bin/radio_button.rs)，可用[独立探针](../../scripts/windows/smoke_radio_button_specimen.py)验证。[Slider](../controls/slider.md)按 WinUI 模板画 32 DIP 行高、4 DIP 轨道、18 DIP 滑块盒与 12 DIP 强调内点，保留 `Header` / `TickPlacement` / `SnapsTo` / `Orientation` 结构，支持五种刻度布局与垂直方向；Fluent 负责受控值、吸附与提交，原生触控负责拖动，可用[独立探针](../../scripts/windows/smoke_slider_specimen.py)验证。 | |
| ComboBox | [组件规范](../controls/combo-box.md)和[源码](../../src/controls/combo_box.rs)记录选中行对齐、列表滚动、展开动效和无障碍行为。Windows 从首帧预留阴影空间，[独立样张](../../showcase/src/bin/combo_box.rs)和 [Windows 探针](../../scripts/windows/smoke_combo_box_specimen.py)覆盖颜色、字体、字号示例及阴影淡入时的弹窗边界。 |
| AutoSuggestBox | [组件规范](../controls/auto-suggest-box.md)和[源码](../../src/controls/auto_suggest_box.rs)记录可编辑文本、调用方过滤、弹层定位和无障碍行为。[独立样张](../../showcase/src/bin/auto_suggest_box.rs)复刻 WinUI Gallery 的基础建议与搜索两个案例。 |
| NumberBox | [组件规范](../controls/number-box.md)和[源码](../../src/controls/number_box.rs)记录数值文本域：调用方持有 `value`（`NaN` 表示空），草稿只在 Enter、失焦与步进前校验；`SpinButtonPlacementMode` 有 Hidden / Inline / Compact 三种，Compact 的两枚 36 DIP 按钮由窗口内 overlay 锚在字段下方；`AcceptsExpression` 按 WinUI 的优先级求值，`ValidationMode` 决定越界与非法文本由谁取舍；`increment` / `decrement` 辅助技术动作按 `SmallChange` 步进。样式取自 WinUI 模板快照 `144a053`；步进按钮按上游：静止透明、无描边（`RepeatButtonBorderBrush` 重定向到透明的 `TextControlButtonBorderBrush`），指针悬停 / 按下才出现 `subtle_fill_hover` / `subtle_fill_pressed`，填充沿用 RepeatButton 模板的 83 ms `BrushTransition`，减少动效时瞬切。字段的静止描边按 `TextControlElevationBorderBrush` 画成同一条 1 DIP 圆角描边上的竖向渐变：`chrome` 用 NSH 的圆角描边整圈画 `TEXT_FIELD_EDGE`，上面叠 NSH 线性着色器渐变补足底部 2 DIP 的 alpha（底缘带与两枚 `mask_radial` + 四分之一圆裁剪的角弧，补量 `TEXT_FIELD_EDGE_FADE` 由软端与强端推出，合成正好到 `TEXT_FIELD_EDGE_STRONG`）；聚焦、禁用与高对比度仍为纯色描边。步进与指示字形在系统装有 Segoe Fluent Icons 且覆盖模板字符（`E70E` / `E70D` / `EC8F`）时画字符，否则退回内置 Fluent System Icons（DirectWrite 逐字符查询一次并缓存）。用[独立样张](../../showcase/src/bin/number_box.rs)把 Gallery 的八个案例排成只有字段和实时输出的两列网格，[Windows 探针](../../scripts/windows/smoke_number_box.py)验证几何、键盘、滚轮、表达式、校验、回绕、禁用、Compact 浮层及字形像素（大小、朝向、镜像、居中），[逐像素采样](../../scripts/windows/smoke_number_box_motion.py)记录按钮填充过渡。 |
| SplitButton 与共享菜单 | [SplitButton](../controls/split-button.md) 的[分裂触发器](../../src/controls/split_button.rs)用一个可访问节点提供独立的主操作与展开／收起；`ToggleSplitButton` 在同一节点上增加受控勾选与强调色外观。与 [DropDownButton](../controls/drop-down-button.md) 共用[开合请求规则](../../src/controls/menu_state.rs)和[平级锚点](../../src/controls/menu.rs)，不共用主操作或勾选逻辑。用[菜单探针](../../scripts/windows/smoke_menu_state.py)核对回调顺序、翻转、事件隔离及回焦；用 [SplitButton 探针](../../scripts/windows/smoke_split_button.py)与 [ToggleSplitButton 探针](../../scripts/windows/smoke_toggle_split_button.py)验证键盘周期、UIA 动作、两半按压与勾选切换。 |
| 弹窗、动效和无障碍 | [Dialog](../../src/dialog.rs) 和 [Carousel](../../src/carousel.rs) 使用[标准按钮](../controls/button.md)及[辅助功能选项](../../src/theme.rs)。弹窗每次打开聚焦 Cancel；卸载后的回焦请求与实际焦点分别验证。见 [Windows 探针与限制](../validation-windows.md#B2)。 |
| 独立交互验证 | [样张入口](../../scripts/windows/specimen_cli.py)记录产物路径、版本和摘要。分别运行 [Dialog](../../scripts/windows/smoke_dialog_specimen.py)、[TextInput](../../scripts/windows/smoke_text_input_specimen.py)、[Carousel](../../scripts/windows/smoke_carousel_specimen.py) 探针。职责和限制见 [A2 验证记录](../validation-windows.md#A2)。 |
| Windows 探针 | [进程与窗口](../../scripts/windows/smoke_windows.py)通过 `probe_session` 管理应用和助手，独立样张通过 `specimen` 等待 UIA 内容就绪。[命令通信](../../scripts/windows/smoke_session.py)在工作线程读写，`eventually` 将外层剩余时间传给命令。超时或损坏的响应会结束会话，完整的 UIA 错误仍可由调用方判断是否重试。[无窗口回归测试](../../scripts/windows/test_smoke_session.py)检查超时、协议和失败回收。 |
| 图标和设计参考 | [图标查找](../../src/icons.rs)和[生成脚本](../../scripts/generate_icons.py)。[WinUI 样式规范](../winui-style-guide.md)记录字体、配色、几何和控件基准。[Fluent token 快照](../../design/fluent-tokens.json)供补充查询。 |

历史行为和视觉夹具可从 [GPUI 迁移档案](../migration-from-gpui.md)查阅。平台与主题的验证结果见 [Windows 验证记录](../validation-windows.md)。
