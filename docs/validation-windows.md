# NSH 原型 Windows 验证

> 本文件引用的 `target/…` 均为本机验证证据目录（被 `.gitignore` 忽略）。2026-11-30 清理仓库时已删除；如需复查，按文中命令与探针重新生成。

## 问题与结果

在独立 Cargo workspace 中验证 Dialog、TextInput 和 Carousel 能否使用 crates.io 发布的 NSH 0.7.2 实现。Gallery 将三个组件放在同一原生窗口，代码入口和运行方法见[原型说明](../README.zh-CN.md)。现有的 GPUI 组件和 Gallery 不参与这次构建。

- Dialog 通过原生模态容器维持键盘循环，用动画呈现退出，并在卸载后显式归还触发器焦点。
- TextInput 保留两个 RichEdit 编辑器，按遮罩状态启用其中一个。切换时向新的编辑器恢复焦点和 UTF-16 选区，旧编辑器清空值并退出指针、焦点及 UIA 路径。
- Carousel 用 NSH 原生动画保持连续位移，循环接缝两侧显示被动预览。其 UIA 分组名称描述当前页面，视觉轨道从 UIA 隐藏。

## 验证记录

下表初始验证对象为原型提交 `c5b7aea9e3be6b5f94dbc6c733a6db2df3bec265`，父提交为 `73558072659ee4f14f374e6b11738cdf6890e32c`。依赖来自锁文件中的 NSH 0.7.2 发布包，本机使用离线 registry 缓存。对照的 NSH 上游工作树为 `0c29b5e3351128f489fe53bfb167160801707191`，Git 工作树干净。

环境为 Windows x64 10.0.26200，rustc 1.98.0，Python 3.14.7，Pillow 13.0.0。原生窗口使用 NSH 的 Windows 渲染器和默认系统字体，浅色原型，150% DPI，客户区 1440 × 1230 px。

| 命令或原生操作 | 结果 | 证据 |
| --- | --- | --- |
| `cargo fmt --all --check`、`cargo clippy --all-targets --locked -- -D warnings`、`cargo build --locked` | 通过 | 在独立 Cargo workspace 运行 |
| `cargo test --workspace --locked`、`cargo doc --workspace --no-deps --locked` | 通过 | 原型暂无 Rust 单测或文档测试，交互由 Windows 探针断言 |
| Dialog，Escape、主按钮、点击遮罩 | 通过 | 验证 Cancel 初始焦点、Tab 循环、模态期间背景退出 UIA、退出期间隐藏 Dialog 角色和焦点、动画后焦点回到触发器 |
| TextInput，直接 Unicode 编辑、F2 切换遮罩、Enter 提交 | 通过 | 自动探针验证原生光标、遮罩像素、单个可见的 `Edit`、`IsPassword`、焦点、UTF-16 光标位置和精确提交值；另在前台用 Ctrl+A 选中 `Fluent 文字`，确认遮罩开关往返都保留 `0–9` 的选区和焦点 |
| TextInput，微软拼音预编辑、候选及提交 | 通过 | 在同一桌面会话中显式激活微软拼音配置后，Windows Forms 原生文本框对照和原型均将 `hanzi` 加空格提交为「汉字」。原型显示带下划线的 `han'zi` 预编辑，候选窗出现在光标旁。再按 Enter，UIA 树中出现 `Submitted: 汉字`。复核步骤见[原型说明](../README.zh-CN.md) |
| Carousel，UIA 调用 Previous、Next 按钮、方向键及半程反向 | 通过 | 验证循环后居中项、反向后落点、UIA 当前页名称和预览隔离 |

[Windows 探针](../scripts/windows/smoke_windows.py)在指定输出目录生成 `native.log`、各阶段 PNG 和 UIA JSON。本机运行的输出目录为仓库根的 `target/nsh-prototype-validation/`。

同一 `c5b7aea9e3be6b5f94dbc6c733a6db2df3bec265` 原型二进制上复验了中文 IME。首次仅确认 zh-CN 键盘布局，两种文本框都输入拉丁字母。复验先在原生对照窗口激活微软拼音配置并确认组字成功，再在原型窗口检查候选和提交。证据保留在本机验证目录的 `ime-candidate-desktop.png`、`ime-committed-uia.json` 和 `ime-submitted-uia.json`。

## Windows 辅助功能复验

复验对象为以 `38f3828ce721e43f923a82809d287382c8912473` 为基准、随本节一起提交的辅助功能改动。继续使用已发布的 NSH 0.7.2，原型通过现有 Windows 绑定只读查询对比度主题和系统色。首次构建 Gallery 时选定调色板，更换对比度主题后重新启动 Gallery。Dialog 和 Carousel 通过 NSH 环境读取动画偏好。测试环境与上表一致，原生窗口输出位于仓库根的 `target/nsh-accessibility-validation/`。

| 命令或原生操作 | 结果 | 证据 |
| --- | --- | --- |
| 原型的 Cargo fmt、Clippy、test、doc、build 与 Git diff 检查 | 通过 | 独立 Cargo workspace 使用锁文件及离线缓存 |
| `cargo deny` Windows x64 依赖图 | 通过，有警告 | 使用项目依赖策略和 2026-11-22 的 RustSec `d1fe6ac` 快照。镜像离线缓存无法核实 crates.io 撤回状态，完整输出见 `target/nsh-accessibility-validation/cargo-deny.log` |
| 普通 Windows Gallery | 通过 | 复验 Dialog 模态与焦点、TextInput UTF-16 和遮罩，以及 Carousel 按键、循环和动画反向 |
| Windows 原生窗口，Gallery 减少动效预览 | 通过 | 首个捕获的可见变化已达到 Dialog 完全打开或关闭状态，Cancel 和触发器分别取得焦点。Carousel 的向左循环、向右返回和前进三个操作首个捕获的轨道画面与最终画面一致 |
| Windows 原生窗口，Gallery 高对比度预览 | 通过 | 探针核对三个组件的文字、边框和键盘焦点像素。Dialog 的实色遮罩盖住背景，输入框收到原生文本，Carousel 报告当前页和焦点。PNG 与 UIA JSON 保存在对应的模式目录 |
| Windows 关闭动画效果和启用真实对比度主题 | 未完成 | 此桌面会话临时设置系统偏好时，`SPI_SETCLIENTAREAANIMATION` 和 `SPI_SETHIGHCONTRAST` 均返回 Win32 错误 5。动画设置的扩大权限请求超时。回读动画仍开启、对比度主题仍关闭。复跑时可按[原型说明](../README.zh-CN.md)使用 `--system-settings` |

负向对照使用同一原型二进制，去掉两个预览启动参数。减少动效探针检出 Dialog 的中间透明度，高对比度探针检出标题未使用指定前景色。

## Windows UI Automation 复验

以 `d50a4cb01791a5ed561c31ef87783224e7aca070` 构建 Gallery，使用随本节提交的自动化探针。Windows x64 10.0.26200，150% DPI，NSH 0.7.2。证据目录为仓库根的 `target/nsh-system-followup/`。

| 操作 | 结果 | 证据 |
| --- | --- | --- |
| Dialog 的打开、Tab 循环和退出 | 通过 | UIA 快照确认初始焦点落在 Cancel，焦点在 Cancel 与 Publish 间循环，Escape、主按钮和遮罩三条退出路径均将焦点归还触发器 |
| TextInput 的密码模式 | 通过 | 明文模式下 `ValuePattern` 读到测试字符串。遮罩模式下只有一个可见的 `Edit`，`IsPassword` 为真，`ValuePattern` 返回空串，`TextPattern` 不可用。`normal/input-masked-uia.json` 中的遮罩检查仅保存布尔结果 |
| Carousel 从第 1 页回绕到第 3 页，再返回第 1 页并用方向键前进到第 2 页 | 通过 | 在 Gallery 窗口的 UIA 子树内订阅 `NameProperty`，收到包含新页码、标题和描述的事件。记录见 `normal/uia-carousel-name-events.json` |
| Gallery 减少动效与高对比度预览 | 通过 | 沿用前一节的像素和交互断言，在 `reduced-motion/` 与 `high-contrast/` 复跑 |
| 系统动画与对比度主题 | 未运行 | 此桌面环境打开辅助功能设置时返回访问拒绝。以 `--system-settings` 复跑的两个模式均在启动 Gallery 前报告前置条件未满足。系统回读为动画开启、对比度主题关闭 |
| Windows 讲述人播报 | 未运行 | 直接启动返回 Win32 错误 740（需要提升权限），键盘快捷键也未启动讲述人。UIA 快照和属性事件已单独核对。交互式桌面的讲述人实测见下节 |

## 真实 Windows 辅助功能复验

以 `fd75385105193951d199ba7b822e921d2b4259d8` 的 Gallery 和探针复验。Windows x64 10.0.26200，150% DPI，NSH 0.7.2。交互式桌面可以更改系统偏好后，在两个模式分别通过 `--system-settings` 启动 Gallery。证据在仓库根的 `target/nsh-live-system-settings/`。

| 系统设置 | 结果 | 原生证据 |
| --- | --- | --- |
| 关闭 Windows 动画效果 | 通过 | Dialog 首次捕获的可见进出场画面已经到达最终位置、不透明度和缩放，焦点从 Cancel 归还触发器。Carousel 三次键盘换页的首个变化帧与最终帧一致。参见 `reduced-motion/` |
| 启用 Windows 高对比黑色方案 | 通过 | Gallery 使用 Windows 的窗口、文本、高亮和高亮文本颜色。核对 Dialog 实色遮罩、TextInput 原生编辑，以及三个组件的边框、文字和键盘焦点。参见 `high-contrast/` |

测试后动画恢复开启，对比度主题恢复关闭，Win32 高对比度标志恢复为 `126`。Windows 把原来返回空串的默认对比方案记为「高对比黑色」。关闭主题后用 Win32 API 传回空方案值，Windows 仍保留该名称。

### Windows 讲述人

在同一桌面运行 Windows 讲述人，以真实按键完成 Dialog 的打开、Tab 循环与 Escape 关闭，切换 TextInput 的遮罩，再用左方向键将 Carousel 从第 1 页回绕到第 3 页。用讲述人键 + Alt+X 打开「语音回顾」，保存只包含测试窗口播报的截图 `narrator/gallery-recap.png`。

- **Dialog**：回顾中有触发器按钮、对话框标题和正文，以及 Publish 和 Cancel 的按钮播报。走查通过 UIA 同时核对 Cancel 初始焦点、Tab 循环和闭合后触发器焦点。早期独立走查确认 Escape 后焦点回到触发器，但未听到触发器被再次播报。关闭播报的单项回归见下节。
- **TextInput**：要求讲述人读取当前项时，遮罩阶段读出字段名和「编辑」，未播报测试字符串。再次按 F2 取消遮罩后，读出同一字段及测试字符串 `VerifyQuartz42`。密码角色的 UIA `IsPassword` 在自动探针中单独确认。
- **Carousel**：从 `Carousel, slide 1 of 3. Design` 左移后，在焦点仍处于轮播时，讲述人主动播报 `Carousel, slide 3 of 3. Validate` 及描述，无需再读当前项。

### Dialog 关闭后的播报回归

Windows x64 10.0.26200，150% DPI，系统动画开启，NSH 0.7.2。以 `9d98eaa` 为基准，使用真实键盘在同一 Gallery 连续执行两轮 Enter 打开、Tab 至 Publish、Escape 关闭。每轮都用 UIA 核对焦点回到 `Open dialog`。不用讲述人命令重读当前项，不在关闭后用 Tab 或鼠标重新聚焦，最后一次性打开语音回顾。

- **基准未通过播报验收**：两轮均归还焦点，转录均只读出对话框内容，关闭后未再读 `Open dialog`。单独同步无障碍焦点或发应用级播报也未通过。
- **修复后通过**：Gallery 将返回状态发布到主窗口内非交互的 `Polite` 实时区域。模态卸载并归还焦点后才更新区域，触发器角色和键盘焦点行为不变。两次 Escape 后转录均新增一行 `Open dialog`，没有要求重读。公开 `fluent_dialog` API 和上游 NSH 均未改动。

语音回顾对照保留在仓库根目录的 `target/nsh-dialog-return-final/before/recap.png` 和 `target/nsh-dialog-return-final/live-region/recap.png`。测试结束后确认讲述人开关恢复关闭。

## 新图库：首批基础控件

以原型分支 `9d98eaa` 及本工作树的 Dialog 播报修复为基准，新增独立 `fluent-nsh-gallery`。Windows x64 10.0.26200、Rust 1.98.0、NSH 0.7.2，客户区 1560 × 1035、150% DPI。普通浅色和图库高对比度预览分别运行 [原生控件探针](../scripts/windows/smoke_controls_windows.py)。本轮不改系统主题。

| 控件 | 已核对的原生行为 |
| --- | --- |
| Button | 鼠标、Space、Enter 各激活一次，焦点仍在按钮；移出释放取消；禁用按钮不可激活 |
| Checkbox | 子项独立控制，汇总项在不选、混合与全选之间更新；UI Automation 的 TogglePattern 值与状态一致，禁用项不改变 |
| RadioGroup | 全组只占一个 Tab 停点，方向键跳过禁用项并循环，UI Automation 的 SelectionItemPattern 与选择一致 |
| Switch | 开关独立切换，TogglePattern 与显示状态一致，禁用项不改变 |
| Gallery | 窗口缩至约 560 DIP 宽后首行卡片改为纵向排列；新入口独立，旧原型正常冒烟通过 |

格式、Clippy、Rust 测试、文档和两个入口的锁定构建通过；探针与截图存于仓库根 `target/nsh-controls-gallery-check/`。迁移仅覆盖默认尺寸和 Gallery 展示的状态，不承诺现有 GPUI API 或全部视觉像素兼容。本轮未覆盖原生深色、其他 DPI / 平台或讲述人的实际播报；高对比度是应用预览，不是系统主题专项复验。

## 统一图库：模态、输入与轮播

基准 `29a4d21`，叠加本轮图库接入、示例复用和 F2 焦点限定。Windows x64 10.0.26200、Rust 1.98.0、已发布 NSH 0.7.2，150% DPI、1560 × 1035 客户区。旧原型入口和公开组件签名不变，GPUI 不变。

[统一图库探针](../scripts/windows/smoke_unified_windows.py) 在同一原生窗口滚动至新增样例，检查 Dialog 打开时基础控件和下方样例不出现在 UIA 树中、Tab 在两个操作之间循环、Escape 归还正确触发器；输入框的左方向键移动光标而不翻页，F2 切换保持值、焦点和选区，遮罩不暴露可读值，离开输入框后 F2 不切换；轮播聚焦后双向回绕，并发出对应页的 UIA 名称变更。基准分支无下方样例，组合探针会在尝试显示样例时失败。

真实微软拼音组字在统一窗口呈现 `han'zi` 和候选窗口，空格提交「汉字」，Enter 将同样的值交给示例的提交回调。Windows 讲述人连续两轮在真实 Escape 后主动播报一次 `Open dialog`，无需重新聚焦或重读；UIA 同时确认两次焦点归还。测试后确认讲述人关闭。证据见仓库根目录的 `target/nsh-unified-check/{unified,ime,narrator}/`。

旧原型普通冒烟、统一窗口基础控件的浅色和高对比度预览、缩窄布局，以及格式、Clippy、Rust 测试、文档和锁定构建通过。统一窗口的讲述人专项只复验 Dialog，合并后的系统主题切换和其他平台未复验。

## 统一图库：反馈表单

基准 `0a5b66c`，叠加本轮 Field、Label、Textarea 和反馈表单差异。Windows x64 10.0.26200、Rust 1.98.0、已发布 NSH 0.7.2、150% DPI，客户区 1560 × 1035。独立 NSH 工作树修改，不改 GPUI 或上游 NSH。

[原生表单探针](../scripts/windows/smoke_form_windows.py) 分别在浅色与图库高对比度预览通过。它点击名称与反馈标签验证原生编辑器收到焦点，提交空表单核对必填错误、首个无效字段焦点和 UIA HelpText；补填后核对错误消失及短评只警告、不阻止提交。测试用 Unicode 输入 `短评`，再用 Enter 换行、用 Tab 移至只读 Reference 与提交按钮，确认 Reference 不可编辑，最终用 Enter 提交两行内容。表单只更新窗口确认信息，不联网、不持久化。

回归对照：横向标签列曾误写 `percentage(33.0)`，把只读编辑器挤出可用布局；改用表示 33% 的 `percentage(0.33)` 后可显示并导航。仅绑定 `accessibility_description` 时，Windows 探针无法在 HelpText 读到必填提示；改用 NSH 的 `hint` 后，提示与实时校验描述均可读。

格式、Clippy、Rust 测试、文档、两入口锁定构建和既有基础控件、统一图库、旧原型的普通冒烟均通过。表单初始、报错及提交证据位于仓库根 `target/nsh-form-check/`。新表单尚未执行真实系统高对比度、讲述人、中文 IME 组字或非 Windows 平台测试；探针没有单独读取 `IsDataValidForForm`，不把 HelpText 通过等同于该属性已验证。

## 可搜索反馈类别：单选 Combobox

基准 `061ce41`，叠加反馈类别组件与探针改动。Windows x64 10.0.26200、150% DPI、Rust 1.98.0、NSH 0.7.2。选中键由表单持有；搜索文字未确认时不进入提交结果。类别可不填，暂不做多选或自由输入。使用原版 NSH 的 RichEdit、列表、键盘路由和 UIA，不改 GPUI 或上游。

| 原生验证 | 结果 |
| --- | --- |
| [表单探针](../scripts/windows/smoke_form_windows.py)，浅色和 Gallery 高对比度预览 | 空结果、按字过滤、方向键跳过禁用 Billing、Enter 选中、Escape 收起并保留编辑焦点。取消无匹配输入后恢复原选择；提交包含明确确认的类别。UIA 核对 ComboBox 角色、展开属性和值 |
| 微软拼音，真实按键 | 键入 `zhongwen` 后出现系统候选；空格只将组字提交成「中文」，焦点和展开状态保持，未误选类别；随后 ↓、Enter 才选中「中文支持」 |
| Windows 讲述人，真实按键 | 基准只读出组合框及展开/折叠，没有读选项。增加等待受控值确认的 Polite 实时区域后，语音回顾读出 `Selected: Bug report`，无需主动重读；验证后讲述人恢复关闭 |

格式、Clippy、单测、文档、锁定构建，以及基础控件、统一图库和旧原型普通冒烟通过。证据存于仓库根 `target/nsh-combobox-check/`（包括 `ime/ime-candidate-desktop.png` 和 `narrator-fixed/recap.png`）。原生深色、其他系统对比主题、其他读屏器和平台不在本轮覆盖范围；讲述人验证的是标签、展开/折叠和确认选中项，不声称逐项方向键浏览播报已验证。

## Gallery 标题栏、导航与搜索

基准是 `280a332408cce4a393e0c9e9e7a88a8893afecdd`，验证范围是本节对应的 NSH Gallery 导航改动。环境为 Windows x64 10.0.26200、NSH 0.7.2、rustc 1.98.0，150% DPI，浅色和 Gallery 高对比度预览。宽窗客户区为 1560 × 1035 px。

Overview 保留完整示例，选单项可直接进入组件页。标题栏承载返回、搜索和系统窗口按钮。宽窗侧栏停靠，窄窗侧栏浮在页面上方。浮层右侧继续绘制原页面，透明点击层负责关闭侧栏。页面容器在浮层展开时禁用指针事件，并通过 UI Automation 属性隐藏子树。页面切换沿用同一批已挂载的组件和原生输入控件，避免重建 RichEdit。

| 命令或原生操作 | 结果 | 证据 |
|---|---|---|
| 独立 NSH workspace 的 fmt、Clippy、test、doc、锁定构建 | 通过 | Clippy 使用 `-D warnings`，两项 Rust 单测通过。依赖来自 NSH 发布包的原有离线缓存 |
| [导航探针](../scripts/windows/smoke_navigation_windows.py)，浅色和高对比度预览 | 通过 | `WM_NCHITTEST` 检查拖动、关闭、按钮与搜索输入；核对搜索、无结果、Enter、Escape、路由、返回和输入值保留。窄窗验证 Tab 循环、背景 UIA 隔离、外侧点击关闭和恢复宽窗。高对比度预览检查三个 caption 字形可见 |
| [基础控件探针](../scripts/windows/smoke_controls_windows.py)、[表单探针](../scripts/windows/smoke_form_windows.py)，浅色和高对比度预览 | 通过 | 既有按钮、选择控件、表单校验、原生编辑、Combobox 及提交 |
| [统一 Gallery 探针](../scripts/windows/smoke_unified_windows.py)及[旧原型探针](../scripts/windows/smoke_windows.py)，浅色 | 通过 | 复验 Dialog 与背景隔离、焦点归还、输入遮罩及 Carousel 键盘和循环 |

回归对照中，只有布局隐藏时，Button 页仍会在 UIA 树中暴露 Checkbox 的 `Select all channels`。NSH 允许显式设置 `PointerEvents::Auto` 的后代覆盖祖先的 `None`。按钮和原生编辑器容器仅在自身禁用或不活动时显式设置 `None`，其余状态继承容器的指针策略。导航探针要求背景退出 UIA，且 Tab 按顺序经过侧栏条目后回到导航开关。

宽窗侧栏展开时，内容面板左上使用 8 个逻辑像素圆角。顶部与左侧 1 个逻辑像素的描边沿圆角连续绘制，普通模式使用浅灰边框色，高对比度预览使用主题前景色。导航探针通过原生截图验证圆角露出的底色、圆弧描边和接近面板底部的分割线。截图位于仓库根的 `target/nsh-content-edge-check/`。

本次圆角与分割线以 `f7e7888800b88387e14b4e356a5cc1ab153135b0` 为基准。锁定构建、fmt、Clippy 和两项 Rust 单测通过。Windows 150% 下的导航与表单探针在浅色及 Gallery 高对比度预览均通过。把基准的原生截图交给新断言时，因缺少圆角后的顶部描边而失败。

窄窗浮层修复以 `0d0d420b287428f252ecc2fc3cd0d7cdf7076455` 为基准。导航探针对比侧栏展开前后右侧的页面像素，并点击右侧露出的编辑框，确认只关闭侧栏、焦点回到导航开关且已输入的值保留。基准截图在右侧页面像素对比中失败。Windows 150% 下的浅色与高对比度预览导航、表单探针均通过，浅色统一 Gallery 探针通过。独立 NSH 的锁定构建、fmt、Clippy、测试和文档构建通过。窄窗浮层的右上和右下角使用 8 个逻辑像素圆角，顶部、右侧和底部以 1 个逻辑像素描边相接。新增像素断言检查两个角露出页面，以及描边从横边沿圆弧接到右边；浅色和高对比度预览的直角浮层截图均被断言拒绝。最终复验截图位于仓库根的 `target/nsh-overlay-rounding-check/`。

初版导航证据保存在仓库根的 `target/nsh-navigation-check/`。此轮覆盖 Gallery 高对比度预览。系统高对比度主题的标题栏、深色、其他 DPI、讲述人实际播报和其他平台尚待复验。

标题栏按钮顺序以 `330207a3115dfa1a376a3ff96574f4a13532bae9` 为基准。返回按钮使用 WinUI 的返回字形，放在导航开关左侧。没有上一页时移出布局与 UIA 树。测试在原二进制上报错 `'Go back' still in the UIA tree`。修复后，Windows 150% 浅色与 Gallery 高对比度预览导航探针均通过，核对了空历史、有历史和消耗最后一条历史三个状态，也验证了标题栏原生命中与窄窗键盘路径。浅色表单和统一 Gallery 探针通过。切页时 UIA 提供程序可能暂时使树遍历或属性读取失效，探针在既有超时内重取完整快照。离线锁定构建、fmt、Clippy、Rust 单测和文档构建通过。截图位于仓库根的 `target/nsh-titlebar-check/`。

## Fluent System Icons

基准为 `330207a3115dfa1a376a3ff96574f4a13532bae9` 加上未提交的标题栏按钮修复。本轮仅修改独立 NSH 原型；GPUI Gallery 和 Windows 任务栏图标未改。上游 [Microsoft Fluent System Icons](https://github.com/microsoft/fluentui-system-icons/tree/a3de63245b4fa49c30e20d9838593a105affe774) 快照归档 SHA-256：`64cd92577fd2a47a7dca08607d1450716b604624e3ee750c3a0bcd77cb256f4d`。生成器 `--check` 核对了四个生成物。

Windows x64 10.0.26200、150% DPI、NSH 0.7.2、rustc 1.98.0。浅色和 Gallery 高对比度预览的[导航探针](../scripts/windows/smoke_navigation_windows.py)验证了打开 Icons、虚拟网格滚动、空结果、名称与尺寸及样式组合筛选、返回后保留筛选和窄窗可见性。对照原生截图，Apps 在宽窗显示、在窄窗随标题隐藏；单色图标随前景色渲染，Color 示例保留渐变。浅色表单和统一 Gallery 探针通过。

独立 NSH workspace 的离线锁定构建、fmt、Clippy、6 项单测和文档构建通过。单测读出全部 20,957 个 SVG 变体，并核对复制表达式保留确切尺寸、样式及书写方向。未向系统剪贴板写入测试数据；未复验讲述人实际播报、深色和其他 DPI。证据位于仓库根 `target/nsh-icons-check/`。

## 标题栏图标改用可移植 SVG

在上一节未提交改动的基础上，把 Segoe MDL2 Assets 返回、菜单字形换成同一上游快照的 16 DIP Arrow Left / Navigation Regular SVG，与 Apps 共用主题着色。按钮大小、原生命中、Tab 和 UIA、返回历史与窄窗行为均不变，未接入 macOS 窗口后端。

Windows 150% 浅色与 Gallery 高对比度预览的[导航探针](../scripts/windows/smoke_navigation_windows.py)均通过。探针验证两个按钮中心绘出了预期宽度的 SVG、菜单为三条分离笔画，同时继续覆盖标题栏命中、返回历史和窄窗键盘路径。替换前的原生二进制因菜单字形宽度为 16.0 DIP 而在 SVG 轮廓断言处失败。生成器核对六个生成物；离线锁定构建、fmt、Clippy、7 项单测和文档构建通过。截图在 `target/nsh-chrome-svg-check/`，未在 macOS 实测。

## 侧栏页面图标

在上一节未提交改动上为十个页面入口添加固定上游快照的 20 DIP Regular SVG，分组标签不变。SVG 与文字共用主题前景色，不增加 UIA 焦点站或可访问名称。资源单独嵌入，不要求打开完整图标目录。

Windows 150% 浅色和 Gallery 高对比度预览导航探针通过，覆盖宽窗停靠、窄窗浮层、图标与文字间隔、两种高对比度选中状态、直接点击图标和原有 Tab 顺序。旧版原生二进制在 Overview 的图标文字间距断言处失败。16 个生成物校验、离线锁定构建、fmt、Clippy 和 7 项 Rust 单测通过。截图位于 `target/nsh-sidebar-icons-check/`；未复验系统对比度主题、深色和其他平台。

## Settings 和应用主题

基准为 `860caa473af7faf4c581151e912b7b6f90edbbdf`。Windows x64 10.0.26200、150% DPI、NSH 0.7.2。侧栏新增固定 Settings 页脚，与组件列表独立滚动，在标题栏搜索筛选期间仍可访问。Theme 由 Gallery 会话持有，沿 NSH 的外观环境更新标题栏、侧栏和样例，包括原生输入框的占位文字。系统对比度颜色优先。

[导航探针](../scripts/windows/smoke_navigation_windows.py)在 Windows 原生窗口验证窄窗进入设置后按一次 Tab 到达主题选择器、宽窗停靠、短窗滚动后页脚位置、Light → Dark → Light、键盘展开和确认、Escape 关闭和 RichEdit 原值保留。NSH 0.7.2 的 Windows Tab 遍历仍会收集只应用 display:none 的零尺寸控件，Gallery 同时应用 visibility:hidden 将它们移出遍历。探针使用 UIA 名称检查当前主题，并对内容区、深色标题栏和停靠侧栏取像素。上一提交的原生二进制在 Settings 入口断言处失败。Gallery 高对比度预览验证主题选择器报告禁用，点击和键盘操作均不会展开。当前 NSH 的 Windows UIA 对 ComboBox 不实现 ValuePattern，且由角色报告 IsKeyboardFocusable，禁用验证以 IsEnabled 及实际交互为准。

离线锁定构建、fmt、Clippy、7 项 Rust 单测、文档和 19 项图标生成物校验通过。基础控件、表单与统一 Gallery 探针通过。证据位于仓库根的 `target/nsh-settings-check/`。本轮未切换实际 Windows 对比度设置，也未复验讲述人或其他 DPI。

## Window backdrop

以 `fcd659c` 为基准，在 Windows x64 10.0.26200、150% DPI、NSH 0.7.2、系统透明效果开启的环境运行[导航探针](../scripts/windows/smoke_navigation_windows.py)。探针用 UIA 核对选择器的焦点、展开和选中值，并在同一个 HWND 上通过 DWM 回读 Mica（2）、Mica Alt（4）、Desktop Acrylic（3）和 Solid（1）。高对比度预览启动时以实色显示并禁用选择器，DWM 保持未设置材质的默认值（0）。

浅色窗口的标题栏取样分别为 Mica `(238, 244, 249)`、Mica Alt `(203, 222, 236)`、Acrylic `(226, 226, 227)`、Solid `(255, 255, 255)`，内容区均为 `(245, 245, 245)`。深色 Mica 和 Solid 也保留独立内容区底色。切换后保留 RichEdit 原值和导航历史。截图和 UIA 快照位于仓库根的 `target/nsh-backdrop-check/`。本轮未测试旧版 Windows 或实际更改系统对比度主题。

Apple Silicon macOS 目标以 macOS 14.5 SDK 通过 Rust 交叉检查及 Clippy。AppKit 窗口的渲染及「降低透明度」运行时通知仍需在 macOS 桌面复验。

## NSH 主线切换

被测基准是合并提交 `8308aba989498229ddea203b3c25eafc9dcd5a90` 加本轮根工作区迁移。旧与新对照：仓库根默认启动器从 GPUI 工作区切换为 NSH Gallery；旧公共 GPUI API 不再由根清单提供，仍可通过[迁移档案](migration-from-gpui.md)复现。NSH 启动器、组件和已有行为一并迁移，不增加新组件。

Windows x64 10.0.26200、150% DPI、Rust 1.98.0、NSH 0.7.2。根工作区 fmt、Clippy、7 项 Rust 单测、文档和两个启动器构建通过。[导航](../scripts/windows/smoke_navigation_windows.py)的普通和高对比度预览、[表单](../scripts/windows/smoke_form_windows.py)、[基础控件](../scripts/windows/smoke_controls_windows.py)、[统一 Gallery](../scripts/windows/smoke_unified_windows.py)及[三组件独立示例](../scripts/windows/smoke_windows.py)的 Windows 原生探针通过，输出在本地 `target/nsh-cutover-check/`。本轮未再次修改真实辅助功能设置或复测 IME、讲述人，也未重新生成旧 GPUI 视觉基线；归档所指提交含原有 43 张 Windows PNG。

macOS Apple Silicon 目标通过 Clippy（包含所有目标，macOS 14.5 SDK 交叉工具链）。AppKit 桌面行为未复验；Windows 和 macOS 的 GitHub Actions 配置已更新，本地验证不代表托管 CI 已运行。固定来源的图标生成器核对 19 个资源。Windows 与 macOS 的锁定依赖经 crates.io 解析，仅使用公开注册表且不包含 GPUI。 Windows 两个启动器还从默认 crates.io 缓存独立构建成功，未使用之前的本地镜像。该独立构建首次在本机 Visual Studio Insiders 编译 `zstd-sys` 时遇到 MSVC D8050（无法将命令行放入调试记录），以 `CARGO_PROFILE_DEV_DEBUG=0` 重试通过；此临时设置未写入仓库。

[审计规则](../deny.toml)为 NSH 0.7.2 的传递依赖 chrono 和 ttf-parser 保留两个未维护公告例外（RUSTSEC-2026-0543、RUSTSEC-2026-0192）。在线拉取公告后另外发现 [RUSTSEC-2026-0620](https://rustsec.org/advisories/RUSTSEC-2026-0620)：NSH 的更新器通过 `ed25519-dalek` 锁定 `curve25519-dalek` 4.x，无法仅更新锁文件到修复版 5.1。锁定的 4.1.3 只有在 nightly 才会编译有问题的 AVX-512 后端；仓库和 CI 固定稳定 Rust 1.98.0，按该公告的稳定工具链规避方案记录单条例外，不关闭其他漏洞公告。维护者在更新 NSH、相关依赖或工具链时复核这三条。最终 `cargo deny --locked check` 使用在线更新后的 RustSec 数据库 `05e4504`（2026-11-29）通过公告、包限制、许可证及来源检查。

## Gallery 响应式侧栏

以 `8b74eda` 为基准。侧栏从 220 DIP 和单一 960 DIP 断点改为 WinUI NavigationView 的三档。客户区从 1008 DIP 起使用 320 DIP 停靠侧栏，手动收起为 48 DIP 图标栏。641 至不足 1008 DIP 默认显示图标栏，可展开为 320 DIP 浮层。低于 641 DIP 时关闭的侧栏完全隐藏。[WinUI 尺寸定义](https://github.com/microsoft/microsoft-ui-xaml/blob/main/controls/dev/NavigationView/NavigationView.idl#L174-L200)

Windows x64 10.0.26200、150% DPI、Rust 1.98.0、NSH 0.7.2。[导航探针](../scripts/windows/smoke_navigation_windows.py)普通模式和 Gallery 高对比度预览通过。UIA 核对 640/641 和 1007/1008 DIP 两侧的布局、图标栏命名、键盘激活、浮层关闭后的焦点及固定 Settings。跨断点保留页面历史、按钮计数和 RichEdit 原值。现有深色、选中及悬停、主题和材质断言通过。旧版原生二进制在 320 DIP 宽度断言失败。控件、表单和统一 Gallery 探针通过。截图及 UIA 快照保存在本地 `target/nsh-pane-check/`。

两个启动器构建、fmt、Clippy、7 项 Rust 单测、文档和 `cargo deny --locked check` 通过。审计数据库为 `05e4504`（2026-11-29）。本机 MSVC 构建使用 `CARGO_PROFILE_DEV_DEBUG=0` 规避 D8050。未复验 macOS 桌面、Windows 实际高对比度主题或其他 DPI。

## Gallery Basic input 分组

以 `8634263` 为基准。Button 从 Controls 下的独立条目移动到可折叠的 Basic input 分组。分组复用 Checkbox 图标，默认收起。展开箭头按 [WinUI NavigationView 模板](https://github.com/microsoft/microsoft-ui-xaml/blob/main/controls/dev/NavigationView/NavigationView_themeresources.xaml#L617-L624) 使用 12 × 12 DIP。Button 页面只有标题，Overview 继续展示原有 Button 示例及激活计数。

Windows x64 10.0.26200、150% DPI、Rust 1.98.0、NSH 0.7.2。[导航探针](../scripts/windows/smoke_navigation_windows.py)的普通模式和高对比度预览通过。探针核对分组的图标、UIA 展开状态、子条目缩进、图标栏的键盘路径、搜索时显示匹配子项、Button 空页和返回后的计数保留。控件、统一 Gallery 和表单探针通过。截图及 UIA 快照保存在本地 `target/nsh-basic-input-check/`。尺寸回归从收起和展开的截图测量箭头笔画，并通过点击箭头展开分组。旧 16 DIP 构建测得 9.3 DIP，超过断言上限 9 DIP。新版普通模式和高对比度预览均通过，证据在 `target/nsh-chevron-size-check/`。

两个启动器构建、fmt、Clippy、7 项 Rust 单测、文档及离线 `cargo deny --locked --offline check` 通过。审计使用缓存 `05e4504`（2026-11-29），未在线刷新。macOS 桌面和 Windows 实际高对比度主题未运行。

## NavigationView API 与独立 Gallery

以本地 `5431413` 加本轮未提交改动为基准。侧栏、标题栏、主题和材质由组件库公开，Gallery 在独立 Cargo 包里提供导航树、选中项、历史、页面焦点和设置值。Gallery 默认启动命令改为 `cargo run -p fluent-nsh-gallery --locked`，两个 Windows 可执行文件保留原名。Dialog 打开按钮和 TextInput 遮罩切换按钮改用公开 Fluent Button。

Windows x64 10.0.26200、150% DPI、Rust 1.98.0、NSH 0.7.2。工作区格式检查、Clippy、8 项 Rust 单测、文档及两个启动器构建通过。离线 `cargo deny --locked --offline check` 通过，使用 RustSec 缓存 `05e4504`（2026-11-29）。锁文件只新增 Gallery 包记录。本机构建使用 `CARGO_PROFILE_DEV_DEBUG=0`。Apple Silicon 目标通过 macOS 14.5 SDK 交叉 Clippy（全部目标），未执行 AppKit 桌面交互。

[导航探针](../scripts/windows/smoke_navigation_windows.py)的普通模式和高对比度预览通过，覆盖宽度断点、Basic input 展开、只含标题的 Button 页面、键盘、鼠标、焦点、历史、深色模式及同一 HWND 的四种材质。首次复验在鼠标停于 TextInput 行时读到了高对比度悬停色。探针现移开真实指针并等待各行恢复静止颜色，再核对图标。这两组最终证据位于本地 `target/navigation-api-check/final-normal-verified/` 和 `target/navigation-api-check/final-contrast-verified/`。控件、表单、统一 Gallery 与独立样例（普通、减少动效和高对比度预览）通过，证据同在 `target/navigation-api-check/`。临时独立调用方用公开 API 启动纯色窗口，再在同一 HWND 验证 Solid → Mica → Solid 的 DWM 值和像素。Windows 实际辅助功能设置和讲述人本轮未复验。

## 回归证据和限制

对照早期实现时，重建已聚焦的 RichEdit 在绘制期间触发 `RefCell already borrowed`。保留编辑器但省略显式恢复选区时，切换遮罩后光标落到末尾。Dialog 省略触发器焦点恢复时，在退出后的 UIA 断言失败。

原型的 NSH 模态窗口在退出动画结束时卸载，期间仍隔离背景输入。Carousel 的 UIA `Group` 在 Windows 报告 `IsKeyboardFocusable=false`，其实际键盘焦点及方向键路径已通过原生探针验证。运行中切换动画偏好、使用其他系统对比度主题及其他屏幕阅读器尚待复验。深色、其他 DPI、粘贴、只读及禁用交互也没有进行原生验证。

## Button 专页

以 `d1f9791` 加本轮未提交改动为基准。Basic input → Button 由只含标题改为 WinUI Gallery 的四组示例：文字按钮（配 Disable button 复选框与点击结果）、图形按钮（50 DIP 图画、独立可访问名称）、内置样式（Primary 与 Subtle 并排）、长文本换行（整宽一组、240 DIP 上限一组）。每组有 Source code 折叠区。触发器使用固定名称和 UI Automation 的展开状态。折叠时从可访问树及 Tab 顺序移除 Copy 和源码。

库层新增 `fluent_button_with(accessibility_label, appearance, disabled, press, content)`：任意子元素、显式可访问名称、与其他入口共享外观与 NSH 按钮行为（指针、键盘、焦点、禁用）。`fluent_button` 的签名、96 × 32 DIP 默认尺寸与调用方行为不变。外壳把前景色交给内容继承（`text_color` 与 SVG 的 `currentColor`），图形按钮因此随默认、强调、弱化外观换色。

页面骨架与 WinUI Gallery 对齐：28 DIP 的页标题留在 `36 / 16` DIP 的水平内边距上（不动标题），滚动区内容改用同一内边距并填满面板（去掉原来 1040 DIP 的上限与居中），所以标题、说明与卡片左缘同一条线，右侧不再留一列空白。卡片的最小宽度从 320 降到 300 DIP：1040 DIP 宽的窗口里面板只剩 720 DIP，内容扣掉两侧 36 DIP 后是 648 DIP，`2 × 320 + 16` 放不下两列，Overview 会塌成单列、`Reminders` 掉到视口外；`2 × 300 + 16 = 616` 仍能并排。这一条是被既有探针抓到的回归（`smoke_controls_windows.py` 报 `'Reminders' did not report {'toggle': 'Off'}`），改小后该探针恢复通过。导航探针的 `check_button_header` 也从写死的左边距改为断言标题左缘等于正文首段左缘（容差 1 物理像素），三种面板宽度都通过。

Windows x64 10.0.26200、150% DPI、Rust 1.98.0、NSH 0.7.2。[Button 探针](../scripts/windows/smoke_button_windows.py)普通模式通过：文字按钮激活后显示计数，勾选禁用后 UIA 报 `enabled = False` 且点击不再改写结果，取消后计数继续；图形按钮只有一个 UIA 节点（名称 `Graphic button example`，角色 Button），点击与空格都能激活；折叠触发器通过 UIA 报告 `Collapsed` 和 `Expanded`，鼠标、空格及 UIA 展开/收起操作均通过。展开时从触发器按 Tab 可到达 Copy，收起后则到达图形按钮。Copy 写入带导入和入口函数的完整 Rust 用法，文字示例以复制时的禁用值初始化；样式组的输出随激活更新；离开再返回后计数保留、标题重新获得焦点；560 DIP 宽窗仍可激活。深色主题下页面底色、卡片、代码块与按钮均可读。高对比度预览模式另跑一次，黑底白字、白描边与黄色焦点标记正常。

同一探针在 d1f9791 的独立 worktree 构建（Button 页只有标题）上运行，停在 'No clicks yet' did not appear，说明断言确实依赖本轮的新内容。

剪贴板通过 `CF_UNICODETEXT` 读取。真实系统高对比度主题、讲述人、其他 DPI 和 macOS 桌面未复验。

## 按钮边框

对照 WinUI 3 Gallery 的按钮截图核对官方源码：`Button_themeresources.xaml` 的 `ButtonBorderBrush` 指向 `ControlElevationBorderBrush`，`AccentButtonBorderBrush` 指向 `AccentControlElevationBorderBrush`，两者都定义在 `Common_themeresources_any.xaml`：

- 形状：`LinearGradientBrush`，`MappingMode="Absolute"`、`StartPoint="0,0"`、`EndPoint="0,3"`，因此只有控件顶部（或翻转后的底部）三个像素处于渐变里；`0.33` 处是 `ControlStrokeColorSecondary`，`1.0` 处是 `ControlStrokeColorDefault`。
- 翻转：**浅色字典**的 `ControlElevationBorderBrush`（第 382 行）带 `RelativeTransform` 的 `ScaleTransform ScaleY="-1" CenterY="0.5"`，深色字典的同一笔刷（第 186 行）**不带**。`AccentControlElevationBorderBrush` 两套字典都带翻转（第 198、397 行）。高对比度字典把两者都换成 `SystemColorWindowTextColor` 的纯色（第 506、508 行）。
- 于是：浅色默认按钮的强边在**底**（16.1% 黑），顶边与两侧是 6%；深色默认按钮的强边在**顶**（9.4% 白），底边与两侧是 7.1%；强调按钮两种主题的强边都在**底**（浅色 40% 黑、深色 13.7% 黑），其余三边 7.8% 白。
- 浅色 token：`#29000000`（16.1%）、`#0F000000`（5.9%）；强调 `#66000000`（40%）、`#14FFFFFF`（7.8%）。深色：`#18FFFFFF`（9.4%）、`#12FFFFFF`（7.1%）；强调 `#23000000`（13.7%）、`#14FFFFFF`（7.8%）。按下与禁用时普通按钮退成纯色柔端，强调按钮的边框为透明。

第一版实现把强边固定在顶部，相当于把深色字典的行为套到了浅色上——这是看图时被指出"加反了"的地方。现在按字典分开：[`Palette`](../src/theme.rs) 的内部颜色常量提供普通和强调描边的强弱两端，`src/controls.rs` 先用浅色字典的顺序铺顶底，再用 `dark(|style| ...)` 变体把两者对调；NSH 的边框只能逐边单色，所以强端独占一条边，三像素的过渡没有画。

[Button 探针](../scripts/windows/smoke_button_windows.py)在 150% DPI 下读客户区像素核对合成结果：浅色 Standard button 顶边 `(240, 240, 240)` = 5.9% 黑叠在 `#FFFFFF` 上、底边 `(214, 214, 214)` = 16.1%；Primary 顶边 `(34, 120, 194)` = 7.8% 白、底边 `(9, 65, 113)` = 40% 黑。深色 Standard 顶边 `(61, 61, 61)` = 9.4% 白叠在 `(41, 41, 41)` 上、底边 `(56, 56, 56)` = 7.1%；Primary 底边 `(15, 81, 141)` = 13.7% 黑叠在 `(17, 94, 163)` 上。高对比度预览下边缘为白色墨色、与黑色填充相差 200 以上。这些断言都写进了探针：普通模式、`--contrast-preview`、`smoke_controls_windows.py` 全部通过。

边界：我们只复刻"一条强边 + 三条柔边"，没有那三个像素的竖直渐变，所以 100% DPI 下强边是一行而不是三行由深到浅；Fluent 2 Web 的按钮本来就是四边同色（`colorNeutralStroke1`），改完后不再与 Web 一致，这是向 WinUI 靠拢的有意取舍。真实系统高对比度主题、其他 DPI 与 100% 缩放未复验。

## 按钮字重

WinUI 的 `Button_themeresources.xaml` 给 Button 样式设的是 `FontWeight="Normal"`、`FontSize="{ThemeResource ControlContentThemeFontSize}"`（14 DIP）与 `FontFamily="{ThemeResource ContentControlThemeFontFamily}"`，三套内置外观都不改字重。我们的文字入口原来用 `FontWeight::SEMIBOLD`（600），所以标签偏粗、按钮也随之略宽；图形与其他内容入口本来不吃这个字重，两个入口因此也不一致。

改为 `FontWeight::NORMAL`（400），字号仍是 14 DIP。150% DPI 下量 Standard button：半粗时按钮宽 214 物理像素（143 DIP）、内部 1071 个暗像素；改成常规后宽 205（137 DIP）、738 个暗像素。探针新增 `label_ink()`，裁掉边框后统计暗像素并断言 `600 < ink < 900`，这样再有人把字重调粗就会红。

## 内容区材质

对照 WinUI 3 的 `controls/dev/NavigationView/NavigationView_themeresources.xaml`：内容区不是一种独立材质，而是在窗口材质上叠一层半透明的层。

- 键：`NavigationViewContentBackground` = `LayerFillColorDefaultBrush`（浅色、深色字典第 8、74 行）；左栏是 `NavigationViewDefaultPaneBackground` = `AcrylicInAppFillColorDefaultBrush`（in-app 亚克力），展开时换成 `SolidBackgroundFillColorTransparent`（透明）；高对比度字典把内容区换成 `SystemColorWindowColor` 实色。
- 值：`LayerFillColorDefault` 浅色 `#80FFFFFF`（50% 白）、深色 `#4C3A3A3A`（30% 的 `#3A3A3A`）；描边 `CardStrokeColorDefault` 浅色 `#0F000000`（6%）、深色 `#19000000`（10%）。
- 几何：`NavigationViewContentGridBorderThickness` = `1,1,0,0`、`NavigationViewContentGridCornerRadius` = `8,0,0,0`，高对比度字典的描边是 `SystemControlTransparentBrush`。

Gallery 通过 [`navigation_view_with_content_background`](../src/navigation_view.rs) 传入 [`Palette::content_layer()`](../src/theme.rs)。默认 `navigation_view` 继续使用不透明的 `Palette::canvas`。高对比度采用同一实色且分割线透明。

像素核对（1560 × 1035 客户区、150% DPI）：内容区 `(247, 250, 252)`，正好是 50% 白叠在 Mica 的 `(238, 244, 249)` 上（`0.5 × 238 + 127.5 = 246.5`、`0.5 × 249 + 127.5 = 252`）；内容区顶边第 72 行 `(232, 235, 237)` 是内容色的 0.94 倍（6% 黑），半覆盖的第 73 行 `(240, 243, 245)`；左边在 `x = 480` 物理像素（320 DIP × 1.5）出现同样的描边。截图 `target/layer-check.png`，左上加倍后的圆角 `target/layer-corner.png`。

探针随之调整（`scripts/windows/smoke_navigation_windows.py`）：`check_docked_content_edge` 不再写死 `(224, 224, 224)`，改为在内容区内部取样、按 `0.94 × 内容` 逐通道推导描边，并断言浅色 Mica 下内容层相对 backdrop 至少差 2。高对比度预览则核对背景、内容和分割线位置均为黑色；`canvas_is` 同时接受不透明画布与"层叠在 backdrop 上"的结果；`check_sidebar_fill` 的基准点从行右侧外改到行的左侧外边，深色容差放宽到 6——深色 Mica 偏蓝，同一行的底色与旁边的面板会差到 5 个色阶。导航探针、Button 探针、controls 探针与 unified 探针均通过。

边界：左栏仍是透明而非 in-app 亚克力（模糊窗口内容没有实现）；层只有在窗口材质不是 Solid 时才看得出来；深色 Mica 的蓝色偏移让像素断言只能给 6 个色阶的容差；100% DPI、真实系统高对比度与 macOS 未复验。

### 内容底色填充到描边内沿

基于 `8e0b189` 和工作树中的 Button 审核修复，在 Windows x64 10.0.26200、150% DPI、Rust 1.98.0 和 NSH 0.7.2 下验证。停靠和紧凑图标栏布局采用 [WinUI Grid 的 InnerBorderEdge](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.grid.backgroundsizing) 绘制方式。内容底色从 1 DIP 上边和左边的内沿开始，外圆角为 8 DIP，内圆角为 7 DIP。共用 [NavigationView](../src/navigation_view.rs) 绘制路径适用于默认实色和调用方传入的内容底色。

- 深色 Solid 左边取样从窗口底色 `(41, 41, 41)` 到描边 `(37, 37, 37)`，再到内容 `(46, 46, 46)`。修复前第一个描边像素和窗口底色相同。[圆角前后对照](../target/navigation-inner-edge/dark-solid-comparison.png)。
- [导航探针](../scripts/windows/smoke_navigation_windows.py)普通和高对比度预览通过，覆盖停靠、紧凑图标栏和浮层的导航行为。浅色、深色 Mica 和深色 Solid 取样按相邻窗口像素计算预期描边色。旧版在浅色顶边断言失败，实测 `(232, 235, 237)`，期望 `(225, 230, 234)`。高对比度预览检查内容区和透明描边对应的黑色。浮层图标取样前将真实鼠标移到标题栏，以读取静止态。额外核对了深色紧凑图标栏的圆角和边线。Button 普通及高对比度预览、Unified Gallery 原生探针通过。
- 工作区构建、格式检查、11 项 Rust 测试、Clippy、文档及离线依赖审计通过。RustSec 缓存为 `05e4504`（2026-11-29），本轮未联网核对更新或撤回。真实系统高对比度、其他 DPI 和 macOS 桌面本轮未复验。

### 浮动侧栏 Acrylic

以 `8e0b189` 加工作树改动为基准。Windows x64 10.0.26200、150% DPI、NSH 0.7.2。浮层跟随 [WinUI NavigationView 的 Acrylic 资源](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/NavigationView/NavigationView_themeresources.xaml#L5)，模糊窗口内页面，再叠加主题着色和 2% 的本地细颗粒。模糊和阴影由 NSH 绘制，混合算法有别于 WinUI Composition。

上一版深色浮层在一块空白区全部为 `(44, 44, 44)`。修复后同一区域约六成相邻像素有 1–4 级亮度差。深色浮层上方空白区和页面标题后方分别平均约 46.3 和 47.2，浅色分别约 250.3 和 245.2。放大对照保留原亮度。[深色前后与 WinUI 对照](../target/navigation-acrylic-grain/dark-grain-comparison.png)

[导航探针](../scripts/windows/smoke_navigation_windows.py)核对纹理、标题的模糊差异、圆角描边、外露页面及阴影。上一版二进制在新增颗粒断言失败。实测关闭 Windows 透明效果时，浅色 `#F9F9F9` 和深色 `#2C2C2C` 均无颗粒，之后恢复系统设置。高对比度预览为纯黑且无阴影。[浅色](../target/navigation-acrylic-grain/normal/overlay.png) · [深色](../target/navigation-acrylic-grain/normal/overlay-dark.png) · [对比度预览](../target/navigation-acrylic-grain/contrast/overlay.png) · [深色实色回退](../target/navigation-acrylic-grain/fallback/dark-fallback.png)

深色浮层分别衰减亮度对比和色度。Windows 原生探针比较同一轮播页面的紫色预览和蓝色卡片。旧版紫色区域平均为 (65.9, 64.9, 66.8)，新版为 (73.4, 59.7, 84.8)。新版蓝色区域平均为 (33.4, 55.5, 72.2)。浅色场景也保留两张浅色卡片的色相。旧版在新增色度断言失败。新版通过标题边缘、圆角、阴影、高对比度预览和关闭透明效果检查。[原生对照](../target/navigation-acrylic-color/carousel-color-comparison.png)

工作区构建、格式检查、Clippy、11 项 Rust 测试、文档生成、离线依赖审计、Apple Silicon 交叉 Clippy 和 Unified Gallery 原生探针均通过。真实 macOS 桌面和真实 Windows 高对比度主题本轮未复验。

## Button 审核修复复验

以 `8e0b189` 加本轮未提交改动为基准。Windows x64 10.0.26200，150% DPI，Rust 1.98.0，NSH 0.7.2。

- 从 Windows Gallery 实际点击 Copy，读取剪贴板导出的文字启用、文字禁用、图形、样式和换行五份 Rust。用 `rustc --edition=2024 --crate-type=lib --emit=metadata` 对公开依赖逐份编译通过。审核基准的图形示例报 `E0308`，换行示例的省略号无法解析。用同一外部编译方式确认旧版 `Palette` 和 `NavigationViewOptions` 的完整结构体字面量仍可用。
- [Button 探针](../scripts/windows/smoke_button_windows.py)普通和对比度预览通过。普通模式核对固定名称、UIA 展开/收起操作、Tab 顺序、从 Copy 收起后焦点回到触发器及剪贴板内容。旧版二进制在披露状态断言失败。实现采用与导航组相同的 NSH View 展开语义。
- [导航探针](../scripts/windows/smoke_navigation_windows.py)普通和对比度预览通过。停靠区普通模式仍核对圆角和分割线，高对比度预览核对内容区及分割线位置的系统预览色。Settings 选中底色在真实鼠标离开行后取样，以区分选中与选中加悬停。基础控件、Unified Gallery 和表单探针通过。
- 工作区格式检查、Clippy、11 项 Rust 测试、文档生成、构建和离线依赖审计通过。RustSec 缓存版本 `05e4504`（2026-11-29），本轮未联网核对更新或撤回。macOS Apple Silicon 目标的跨平台 Clippy 通过（macOS 14.5 SDK）。真实高对比度主题、讲述人和 macOS 桌面未复验。探针输出在 `target/button-review-fix/`。

## WinUI 样式规范对齐

以 `d715790` 加本轮未提交改动为基准。Windows x64 10.0.26200，150% DPI，Rust 1.98.0，NSH 0.7.2。按 [WinUI 样式规范](../docs/winui-style-guide.md) 修正颜色、控件度量、对话框与 Gallery 排版。

- 调色板改成"最底层实色加分层"：`canvas` 取 `SolidBackgroundFillColorBase`（`#F3F3F3` / `#202020`），`ink`、`muted`、`section_border` 在给定背景上按 WinUI 的 alpha 合成，混合在线性空间完成。实测 50% 白叠在 Mica `(238, 244, 249)` 上得到 `(244, 247, 250)`，与线性混合相符，sRGB 直接插值会得到 246。卡片描边 `CardStrokeColorDefault` 浅色 6%、深色 10%。
- 按钮改为 WinUI 的 `11, 5, 11, 6` 内边距、32 DIP 高、宽度随内容（原先固定 96 DIP 最小宽），字重 400。实测 `Standard button` 134.67 × 32、`Primary style button` 160 × 32、`Subtle style button` 152 × 32 DIP。抬升描边浅色下沿 16%、深色上沿 9.4%、强调按钮两种主题都在下沿，像素实测 `(240, 240, 240)` 与 `(214, 214, 214)`，与 WinUI 的 6% / 16% 一致。
- 复选框 20 DIP 方框、4 DIP 圆角、120 DIP 最小宽；单选 20 DIP 圆点、10 DIP 内点、120 DIP 最小宽；开关轨道 40 × 20 DIP、滑块 12 DIP、行程 20 DIP。对话框按 `ContentDialogMinWidth` / `MaxWidth` 改为 320–548 DIP，底色取窗口底色、描边浅色 16%、深色卡片描边、高对比度用文字色；实测宽度 544 DIP、底色 `(243, 243, 243)`、描边 `(204, 204, 204)`。
- 侧栏补齐四态：静止透明、悬停 `SubtleFillColorSecondary`、按下 `SubtleFillColorTertiary`、选中 `Secondary` 加 3 DIP 指示条。标题栏按钮同样有按下态，高对比度沿用系统高亮色。
- Gallery 排版对齐规范：页面标题 28 DIP、示例标题与卡片标题 14 DIP 半粗、状态行与代码块 12 DIP、Icons 页标题 28 DIP。
- [Button 探针](../scripts/windows/smoke_button_windows.py)普通与高对比度预览通过；[导航探针](../scripts/windows/smoke_navigation_windows.py)连续两次通过，新增真实鼠标按住的按下态取样；[基础控件](../scripts/windows/smoke_controls_windows.py)与 [Unified Gallery](../scripts/windows/smoke_unified_windows.py) 探针通过。
- 探针口径同步改为从相邻像素推导期望值：内容描边由 `0.94 × 内容色` 推出，浮层描边由局部填充色按 6% / 9.8% 推出，不再写死旧调色板的数值。
- 边界：强调色仍是固定蓝色而非系统强调色（NSH 无读取 API）；卡片表面保持不透明，规范表未列 `CardBackgroundFillColorDefault`；未实现文字缩放；浮动侧栏的模糊由 NSH 绘制，混合算法与 WinUI Composition 不同。100% DPI 与其他缩放、真实系统高对比度、讲述人与 macOS 桌面本轮未复验。

## Button 案例程序（showcase）

以当前未提交改动为基准，Windows x64 10.0.26200，150% DPI，NSH 0.7.2。新增 `showcase` 包，只渲染一个组件、不带 Gallery 外壳，用来逐项对照 WinUI Gallery 的 `ButtonPage.xaml`。

- 内容取自官方 `ButtonPage.xaml`（`6da9e3ab`）：`ButtonSimple`（文字按钮加 `Disable button` 与点击输出）、`ButtonWithImage`（50 × 50）、`ButtonBuiltInStyles`（WinUI 的三套内置样式 Default、Accent、Subtle）、`ButtonWrapping`（两条整宽长文本加两条 `MaxWidth=240` 换行按钮）。被官方注释掉的 `ButtonRevealStyle` 不实现。
- `specimen_theme` 支持 `--light`、`--dark`、`--high-contrast-preview`、`--reduced-motion`，探针据此产出三张渲染。
- [案例探针](../scripts/windows/smoke_button_specimen.py)通过：六个按钮与两条输出节点齐全；点文字按钮得到 `You clicked: Standard button`，第二次点击得到 `· 2 clicks`；勾选 `Disable button` 后按钮 `IsEnabled=False` 且点击不改变输出；取消勾选后再点得到 `· 3 clicks`；图形按钮点击与空格激活都生效；两个 240 DIP 上限的按钮宽度不超过 240 × 缩放且高度增长到三行，两条整宽按钮宽度不小于面板宽减 74 × 缩放；浅色、深色、高对比度三张截图的背景分别落在 `(243, 243, 243)`、`(32, 32, 32)`、`(0, 0, 0)`。
- 截图前把指针移出窗口并重发 `WM_MOUSEMOVE`，否则 `PrintWindow` 可能抓到悬停淡出的中间帧，第一条整宽按钮会显示成 `(245, 245, 245)`。
- 边界：案例程序只覆盖 Button；三套外观都是 WinUI 的内置样式，官方 Button 页同样只有这三项；真实系统高对比度、讲述人与 macOS 未在此程序上复验。

## 按钮下沿：与官方逐像素对照

用户反馈"白色为底的按钮下面那条灰色的线没有官方的深"。本轮直接打开本机安装的 WinUI 3 Gallery（`Microsoft.WinUI3ControlsGallery` 3.0.4，150% DPI）在 Button 页取像素，再与我们对齐。

- 官方实测（`Standard XAML` 按钮，UIA 屏幕坐标 `[681, 631, 248, 48]`，客户区原点 `(125, 186)`）：按钮填充 `(251, 251, 251)`，上沿与左右各两行 `(229, 229, 229)`，**下沿两行 `(204, 204, 204)`**，周围卡片 `(243, 243, 243)`。
- 差值来源：WinUI 的样式设 `BackgroundSizing="InnerBorderEdge"`，填充止于描边内沿，描边与**页面**做 alpha 合成——`ControlStrokeColorSecondary` 16.1% 黑叠在 243 上正好是 204。NSH 把描边画在填充**之上**，同样的 16.1% 白底合成得到 214，因此我们的线比官方浅 10 个色阶，正是用户看到的现象。
- 改法：`Palette::CONTROL_EDGE` / `CONTROL_EDGE_STRONG` 不再存原始 alpha，改存"WinUI 的描边色在页面底色上合成后的像素"，深色 `#303030`（48）与 `#353535`（53）。强调按钮的描边本来就叠在自己的强调色填充上，保持 alpha 不变。
- 浅色的两档按**墨量**而非像素值配平：1 DIP 在 150% 下是 1.5 设备像素，我们只能画一整行加一行半覆盖（例如 222 与 238），官方是两整行 229 / 204。按 `Σ(255−值)` 计墨量，官方上沿 52、下沿 102；取上沿 `#DEDEDE`（222/238，墨量 50，96%）与下沿 `#B6B6B6`（182/218，墨量 112，110%）最接近，深色下沿 48。
- 探针改为断言绝对像素：[Button 探针](../scripts/windows/smoke_button_windows.py) `check_border` 浅色断言 222 / 182、深色 53 / 48，强调按钮断言 `(34, 120, 194)` / `(9, 65, 113)` 与深色 `(36, 107, 170)` / `(15, 81, 141)`；普通与高对比度预览通过。浅色页面变短后，`check_border` 会先把目标滚到整块进入客户区再截图，否则采到的是滚动前的坐标。
- 新增单测 `the_elevation_edges_render_the_winui_pixels`（`src/theme.rs`）。
- 需要说明的是：本轮之后填充改为 WinUI 的 `ControlFillColorDefault`（`#B3FFFFFF` 叠在页面上即为 251），所以"我们是不透明 `#FFFFFF`"这条差异已经消失；剩下的差别只在描边内沿的合成顺序（见上一段）。

## 按钮配色与悬停：改按 WinUI 的令牌

用户看过官方 Gallery 的悬停效果后提出三条：用 WinUI 的命名（不要 Fluent Web 的 `primary/secondary/outline/subtle/transparent`）、按 WinUI 的 Button 颜色做（强调色不做系统读取，就用 WinUI 的蓝）、悬停也照 WinUI。

- 命名：`ButtonAppearance` 收成正交的三值 `Default`、`Accent`、`Subtle`，分别对应 `DefaultButtonStyle`、`AccentButtonStyle`、`SubtleButtonStyle`。原来的 `Primary/Secondary/Outline/Transparent` 全部移除，调用方同步改名。
- 填充：不再存不透明色号，改为存 WinUI 的不透明度图层——`ControlFillColorDefault #B3FFFFFF`、`…Secondary #80F9F9F9`、`…Tertiary #4DF9F9F9`、`…Disabled #4DF9F9F9`（深色 `#0FFFFFFF`／`#15FFFFFF`／`#08FFFFFF`／`#0BFFFFFF`），悬停与按压时与按钮背后的页面合成。强调色取 `SystemAccentColorDark1` 的默认值 `#0067C0`（深色取 `Light2` `#4CC2FF`），悬停／按压只把同一颜色降到 90%／80% 不透明度，文字用 `TextOnAccentFillColorPrimary`（浅色白、深色黑）。
- 实测（150% DPI，`showcase` 的 Button 案例程序，指针真实进入按钮）：浅色默认样式静止 `(251,251,251)` → 悬停 `(246,246,246)`；强调样式静止 `(0,103,192)` → 悬停 `(24,117,197)`；弱化样式静止页面 `(243,243,243)` → 悬停 `(234,234,234)`。深色分别为 `(45,45,45)` → `(50,50,50)`、`(76,194,255)` → `(72,178,233)`、`(32,32,32)` → `(45,45,45)`。与官方 Gallery 上量到的 251/246 和 `(0,103,192)`/`(25,117,197)` 一致（强调悬停差 1 个色阶，来自 90% 合成时的取整）。
- 探针：[`smoke_button_specimen.py`](../scripts/windows/smoke_button_specimen.py) 的 `check_styles` 现在同时断言静止与悬停六个数，`hover_fill` 会先把窗口抬到最前、再用 `SetCursorPos` 把指针放进按钮中心，量完移开。
- 排查记录：悬停一开始量不到，六种做法（`PostMessage`/`SendMessage` 的 `WM_MOUSEMOVE`、`SetCursorPos`、`SetForegroundWindow`、`mouse_event` 绝对移动、先移出再移入、每步等 1.5 秒）都只读到静止值。根因是坐标算错：UIA 的 `bounds` 已经是屏幕坐标，脚本又加了一次客户区原点，指针实际落在按钮外。改成直接使用 `bounds` 后一次通过。这条也写进了 `hover_fill` 的注释。
- 未验证：真实系统强调色（`HKCU\…\DWM\ColorizationColor` 变化后按钮不会跟着变，因为读不到系统色）、系统高对比度下的强调按钮、按下态与禁用态的像素（本轮只覆盖静止与悬停）、macOS 与 Linux。

## 界面字体

用户问"我们现在用的字体是什么"。此前我们没有设过字体族，只有源码面板显式用了 `Cascadia Mono`，其余全部继承平台默认。

- WinUI 3 的模板只写 `FontFamily="{ThemeResource ContentControlThemeFontFamily}"`，该资源是 `XamlAutoFontFamily`：Windows 11 上解析为 **Segoe UI Variable Text**，Windows 10 上回退 **Segoe UI**；两者度量相同（14 DIP 的 `Standard button` 在 150% 下都是 149 设备像素）。
- 不设族名时直接落到系统 UI 字体：本机（中文）是 **Microsoft YaHei UI**，同一串标签墨迹 163 × 17，比 Segoe UI 宽约 9%。
- 改法：新增 [`UI_FONT`](../src/theme.rs)，在 [`fluent_window`](../src/window.rs) 的内容根上按它设置族名，所有子元素继承；调用方仍可在自己的元素上覆盖。实验确认继承生效：把容器设成 `Segoe UI Variable Text` 或 `Segoe UI`，标签墨迹都是 149 × 16。
- 平台取值：`UI_FONT` 是 `Option<&str>`。Windows 是 `Some("Segoe UI")`；**macOS 与 Linux 是 `None`**，即不设族名、由 NSH 跟随平台 UI 字体（macOS 的 SF Pro、Linux 发行版自己的 UI 字体）。原因有两层：Segoe UI 只在 Windows 上安装（macOS/Linux 没有），且它是微软专有字体、不能随应用分发。若在 macOS 上强行写 `Segoe UI`，`nsh-platform-macos/src/text.rs` 的 `listed_fonts` 找不到族名，会打一条 `font family ... is not available; using the system font` 并回落到系统字体——功能不变，但每个窗口多一条无意义告警，所以改成不设。单测 `the_ui_font_follows_the_platform` 锁住这条平台差异。
- 探针加了字体证据：[案例程序探针](../scripts/windows/smoke_button_specimen.py) 的 `label_ink()` 断言 `Standard button` 的墨迹宽度等于 `round(149 × scale / 1.5) ± 5`；[Button 探针](../scripts/windows/smoke_button_windows.py) 的暗像素数从 738（YaHei）降到 538，界改为 470–620，并记录加粗（766）会越界。
- 差异与边界：只给一个族名，没有 Win11 Variable 字体的 optical size 轴；中文缺字仍由 DirectWrite 回退（与 WinUI 相同）；系统级"文字大小"缩放未验证；macOS/Linux 的字形与度量由各自系统字体决定，本仓库只有 Windows 的原生验证，macOS 仅 Apple Silicon 交叉 Clippy，因此"macOS 跟随 SF Pro"是读 NSH 源码得出的结论，未经真实窗口测量。
- 探针校准：换字体后页面变短，`smoke_navigation_windows.py` 的浅色 Acrylic 幽灵对比从约 3.2 降到 1.3（更亮的 `surface` 与分层墨色），阈值从 3 调到 1，并注明不透明窗格会量到 0.0。

## 按钮填充过渡：WinUI 的 83 ms

用户要求把按钮的动画也按 WinUI 做。官方 `Button_themeresources.xaml` 里，模板的 `ContentPresenter` 带 `<BrushTransition Duration="0:0:0.083" />`；四个视觉状态用 `DiscreteObjectKeyFrame KeyTime="0"` 同时赋 Background、BorderBrush、Foreground，本身没有时长。也就是说：**只有填充在过渡，其余是瞬切**。

- 改动：`src/controls.rs` 新增 `FILL_TRANSITION_MS: f32 = 83.0`，在 `button_shell` 的 `.bg(resting)` 之后接入 `.transition_colors().duration(FILL_TRANSITION_MS)`。全仓只有这一处构造 `nsh_base::button()`，`fluent_button` 与 `fluent_button_with` 都会经过它。
- 行为：三套外观的填充改为 83 ms 淡到新值，终值不变（`check_styles` 的六个静止/悬停断言仍全部通过）。
- 现场采样（150% DPI，浅色，`PrintWindow` 逐帧取按钮左侧内 5 px）：默认 `251 → 250@58ms → 248@70ms → 246@88ms`；强调 `(0,103,192) → (8,108,194)@58ms → (16,112,195)@71ms → (23,116,197)@85ms → (24,117,197)@102ms`。
- 回归证据：探针新增 `check_transition()`，要求末帧等于悬停终值、且样本中出现严格处于两个端点之间的中间值，并打印全部样本。定向破坏（删掉 `.transition_colors()` 与 `.duration(...)` 两行、重建、只跑该检查）报
  `'Default style button' jumped from (251, 251, 251) to (246, 246, 246) with no frame between: [(0, (251, 251, 251)), (20, (246, 246, 246)), …]`，三组采样全部首帧即终值；还原后重新通过。
- 时长复核（临时实验，未入库）：把常量临时改成 `830.0` 重建，同样的采样间隔下 `251 → 250@240ms → 249@300ms → 248@360–421ms → 246@481ms`，而 83 ms 版本在 120 ms 已到位。说明淡变长度确实由该常量决定，而不是碰巧命中了别的默认值。
- 精度边界：`PrintWindow` 每帧约 15 ms，且 251→246 只有 5 个灰阶，淡变尾部在量化后与终值不可分。因此本记录只能证明"过渡存在、长度随常量变化"，不能反推 easing 曲线或 83 ms 的精确落点。
- 已知偏差：NSH 的颜色过渡是一个整体（`TransitionProps::COLORS` 覆盖背景、边框、描边、阴影、文字），而 WinUI 只过渡背景。后果是边框与焦点环也会淡 83 ms。要拆开需要在按钮上再叠一层只做填充的元素，约 20 行且会改变命中与绘制顺序，本次不做，写进[样式规范](winui-style-guide.md#动效)的偏差说明。
- 验证矩阵（按用户要求不运行 gallery 测试）：`cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --exclude fluent-nsh-gallery --locked`（12 passed）、`cargo doc --workspace --no-deps --locked`、`cargo check -p fluent-nsh-gallery --locked` 全部通过；[案例程序探针](../scripts/windows/smoke_button_specimen.py) 的 light、dark、contrast 三组渲染全部通过。
- 未验证：深色与高对比度下的过渡采样（只采了浅色）、系统"关闭动画效果"时的实际表现（NSH 的 `reduce_motion` 分支决定瞬切，但探针没有切系统开关去断言）、边框与焦点环一起淡的观感是否可以接受、macOS 与 Linux。

### 按下时标签的变化

用户提出"按钮一直按住的时候字体透明度好像也变化了"，于是回头核对了官方模板。

- 官方：`ButtonForegroundPressed` 是 `TextFillColorSecondaryBrush`（浅色 `#9E000000`、深色 `#C5FFFFFF`），强调按钮是 `TextOnAccentFillColorSecondaryBrush`（浅色 `#B3FFFFFF`、深色 `#80000000`）；这些是 Pressed 状态里的 `DiscreteObjectKeyFrame KeyTime="0"`，**不参与** `BrushTransition`。也就是说：按住时文字一下子变淡、松手一下子回来，只有填充在过渡。
- 改前的实测（临时脚本逐帧取标签笔画的中心像素）：`fluent_button` 的标签在按住 280 ms 内一直是 `(26, 26, 26)`，完全不变——它的标签自己设了静止的 `ink`，把外壳 `.active` 里的按下色挡住了；而 `fluent_button_with` 的内容因为继承外壳颜色会变淡。同样是按钮，两条路径行为不一致，且前者与 WinUI 不符。
- 改法：`fluent_button` 的标签去掉自己的 `.text_color(...)`，改为继承外壳（外壳本来就有静止、禁用和 `.active` 的按下色），并删掉随之无用的 `ink` 绑定。
- 改后实测：默认 `(26, 26, 26)` → `(93, 93, 93)`（`#9E000000` 叠在 245 的按下填充上），强调 `(255, 255, 255)` → `(193, 218, 239)`（70% 白叠在按下填充上）；按住后的第一帧（38 ms）就已是终值，中间没有渐变帧——与"离散赋值"一致。
- 回归：[案例程序探针](../scripts/windows/smoke_button_specimen.py) 新增 `check_press_label()`，真实按下鼠标、连采 6 帧，要求每一帧都落在"静止"或"按下"两端（20% / 80% 分界），并打印两端值。定向破坏（把标签颜色钉回 `palette.ink`）报 `'Default style button' keeps its label at (26, 26, 26) while held: [(26, 26, 26), …]`；复原后探针重新通过。
- 未验证：深色下的按下标签、系统"关闭动画效果"时按下态的表现、键盘 Space 按住的像素。

### 弱化按钮的悬停动画：与官方逐帧对照

用户要求核对 WinUI 的 subtle button 悬停动画。官方模板里弱化按钮走的是同一个 `BrushTransition`（83 ms），起点 `SubtleFillColorTransparent`、终点 `SubtleFillColorSecondary`（浅色 `#09000000`，落在页面 `#F3F3F3` 上是 234）；文字在悬停时不换色。

两边都用"抬起窗口 + 真实绝对指针移动"逐帧采样按钮左侧内 5 px（150% DPI、浅色）：

| 时间 | 官方 Gallery | 本库 |
| --- | --- | --- |
| 静止 | 243 | 243 |
| ~50 ms | 240 | 240（58 ms） |
| ~72 ms | 238 | 237（70 ms） |
| 到位 | 234（91 ms） | 234（94 ms） |

结论：**终点值、淡变方向、时长与可见窗口都一致，不需要改代码**。两边的中间帧对齐在 1 个灰阶以内；`PrintWindow` 每帧约 15 ms、整段只有 9 个灰阶，无法据此区分 easing 曲线，只能说明"同样是 83 ms 的填充淡入"。

方法上的一个坑值得记下：只调 `SetCursorPos` 不会让 WinUI 的按钮进入悬停态，必须再发一次 `mouse_event(MOUSEEVENTF_MOVE|MOUSEEVENTF_ABSOLUTE)`（按虚拟屏幕尺寸归一化坐标）；本库的探针用 `SetCursorPos` 就够，两边机制不同。

回归方面：[案例程序探针](../scripts/windows/smoke_button_specimen.py) 的 `check_transition()` 现在覆盖三套外观（默认 251→246、强调 `(0,103,192)`→`(24,117,197)`、弱化 243→234），每一组都要求出现严格介于两端的中间帧且末帧等于终值；删掉 `.transition_colors()` 后三组同时失败。

### 反向淡出：官方有没有、我们要不要

用户问鼠标离开时是否也该有动画。官方仓库的答案是"有，但没有单独的离场动画"：`Button_themeresources.xaml` 把 `BrushTransition`（83 ms）挂在 `ContentPresenter.BackgroundTransition` 上，指针离开时进 `Normal` 状态，`Background` 被设回 `ControlFillColorDefaultBrush`——隐式过渡对两个方向一视同仁，于是同一段 83 ms 反向播一次。模板里没有 `PointerExited` 触发器、没有 `ExitThemeAnimation`，也没有缩放或位移。

我们的实现本来就是这条路（`src/controls.rs` 的 `.transition_colors().duration(83.0)` 挂在同一个元素上，状态变化时由 NSH 的 `transition::restyle` 驱动），实测也确实淡回去：

| 外观 | 悬停值 | 离开后逐帧 |
| --- | --- | --- |
| 默认 | 246 | `248@52ms → 249@73ms → 250@96ms → 251@120ms` |
| 强调 | (24,117,197) | `(19,114,196)@45ms → (5,106,193)@63ms → (2,104,192)@80ms → (0,103,192)@103ms` |
| 弱化 | 234 | `235@44ms → 237@59ms → 242@80ms → 243@102ms` |

所以不需要改产品代码；这一轮做的是把它写进回归，防止以后退化成瞬跳。

- `check_leave()`（[案例程序探针](../scripts/windows/smoke_button_specimen.py)）对三套外观各取离开后的 10 帧，要求末帧等于静止值、且样本里出现严格介于悬停值与静止值之间的中间帧；它排在进入检查之前，删掉 `.transition_colors()` 后先在这里失败：`'Default style button' jumped back from (246, 246, 246) to (251, 251, 251) with no frame between: [...]`。
- 探针自身修了一个坑：窗口刚出现时第一次把指针挪到按钮上可能被吞掉（读回静止值），现在 `hover_fill()` 会先把指针移开再移回、最多重试四次，直到读数变化为止。

### 2026-12-03 Button API 与状态样式

被测版本为 `8188dca` 加本轮未提交的 Button 差异。环境为 Windows x64 10.0.26200、150% 缩放、Segoe UI、rustc 1.98.0，使用 NSH 0.7.2 Windows 渲染器。

运行 `cargo build -p fluent-nsh-showcase --bin button --locked --offline` 后，执行 `python scripts/windows/smoke_button_specimen.py --out target/button-api-alignment/verified`。格式检查、12 项库测试、库与 showcase 的 Clippy 和文档生成均通过。Gallery 通过 `cargo check -p fluent-nsh-gallery --all-targets --locked --offline`。

- 用键盘激活动态文字按钮后，绘制文字和 UI Automation 名称同时从 `Save` 变成 `Saved`，焦点仍在按钮上。图标按钮以传入的名称暴露为一个 Button。基础指针与键盘激活、禁用填充和换行检查通过。
- 浅色和深色的 Subtle 悬停探针在同一帧读到已经到达目标色的边框和仍在过渡的背景，并检查按下、松开和移出。浅色的三种外观均采到淡入与淡出的背景中间值。83 ms 和线性缓动来自实现配置，屏幕采样包含输入派发和绘制的延迟。`--reduced-motion` 下，Subtle 进入和离开都只采到起点及终点颜色。
- 高对比度预览下，Default 和 Subtle 的悬停、按下从原来的浅灰底配白字换为黑底配黄字。Accent 的静止、悬停和按下分别测得黄底黑字、白底黑字、黑底黄字。真实 Windows 对比度主题和系统动画开关保留为待复验项。macOS 也未做原生验收。

本机证据保存在 `target/button-api-alignment/verified/`，含浅色、深色、高对比度、减少动效及动态标签的截图和日志。


## DropDownButton

用户要求按 WinUI 的 DropDownButton 做首个实现，规格先落在 [参数与状态](../controls/drop-down-button.md)。

- 官方源码（`winui3/release/1.5-stable`，提交 `4c6485c`）：模板是两列 Grid，`ContentPresenter` 与 12×12 的 `AnimatedIcon`；`Grid.BackgroundTransition` 为 83 ms `BrushTransition`，四个视觉状态全是 `DiscreteObjectKeyFrame KeyTime="0"`；chevron 静止取 `TextFillColorSecondary`、悬停与按下取 `Tertiary`、禁用取 `Disabled`，方向与文字相反；展开期间没有独立视觉状态。
- 官方 Gallery 3.0.4.0（150% 缩放）实测：文字触发器 117×48 物理像素即 78×32 DIP；菜单左沿与触发器对齐、顶部距触发器底部 6 物理像素即 4 DIP；指针、Space、Enter 都能展开并聚焦首项；Escape、空白点击与 Expand／Collapse 都通过。
- 本库实现：触发器是按钮形状的视图，接进 NSH `Menu` 的触发器槽；菜单表面画在 `Menu` 的子视图上；`fluent_menu_item` 负责行。`palette.ink_tertiary` 是这一轮新加的令牌（`TextFillColorTertiary`，浅色 `#72000000`、深色 `#87FFFFFF`）。
- 实测（150% DPI）：触发器 188×48 物理像素即 125×32 DIP；菜单 168×162 即 112×108 DIP；间距 6 物理像素即 4 DIP，左沿对齐；三行各 45 物理像素即 30 DIP；UIA 里触发器是单个 `Button` 节点，带 `expanded: Expanded|Collapsed` 与 `has_popup`，`Menu` 节点本身不可聚焦。
- 探针 `scripts/windows/smoke_drop_down_button.py` 覆盖：关闭态、指针打开的位置与尺寸、选择命令后的输出与回焦、Escape 回焦、Space 打开、图标触发器、禁用开关、浅色与深色的触发器填充（251/246 与 45/50）和深色菜单表面（41）。light 与 dark 两轮均通过，并保存了 `light.png`、`light-open.png`、`dark.png`、`dark-open.png`。
- 定向破坏（`target/breakage_drop_down.py`，逐个删一行、重建、跑整份探针、`finally` 还原并重建）三条全部按预期失败：删 `.offset(px(4.0))` 报 `the flyout sits 0.0 DIP below its trigger, not 4.0`；删触发器上的 `.disabled(disabled)` 报 `the switch did not disable the trigger`；删项的 `.on_select(select)` 报 `choosing a command did not report it`。
- 已知偏差：①NSH 弹层按自身边界裁剪，`shadow_lg()` 会被切成硬边灰框，所以菜单只有 1 DIP 发丝线、没有投影与亚克力底；②chevron 是静态 12 DIP SVG，不播 `AnimatedIcon` 的图形动画；③行内边距固定取窄版 11/4/11/5；④指针聚焦时也画焦点环，WinUI 只在键盘聚焦时画；⑤菜单入场没有动画。
- 未验证：贴边翻转与滚动跟随、系统返回键、展开态下指针悬停在触发器上的颜色、真实高对比度主题、macOS。

### 验证矩阵

按用户要求不带 gallery 运行测试。

- `cargo fmt --all --check`：通过。
- `cargo clippy --workspace --all-targets --locked -- -D warnings`：通过（只有既有的 unused dependency 警告）。
- `cargo test --workspace --exclude fluent-nsh-gallery --locked`：12 passed。
- `cargo doc --workspace --no-deps --locked`：通过。
- `cargo check -p fluent-nsh-gallery --locked`：通过（只编译，不运行）。
- `scripts/windows/smoke_drop_down_button.py`：light 与 dark 全部通过。

### 2026-12-03 DropDownButton 复用 Button 外壳

被测版本为 `8071ad4` 加本轮未提交的 DropDownButton 工作树，在 Windows x64 10.0.26200、150% 缩放、Segoe UI、NSH 0.7.2 Windows 渲染器下验收。文字、图标触发器复用 Default Button 外壳。菜单开合、定位和 UI Automation 状态由 NSH Menu 的触发器槽处理。

- 旧实现的文字触发器静止态上下描边同色，浅色都是 222，深色都是 48。按压文字浅色保持 26，深色保持 255。复用后，静止描边的上／下缘分别为浅色 222／182、深色 53／48。浅色按压文字从 26 切到 93，深色从 255 切到 206。Chevron 继续独立按状态着色。取样位置为控件水平中心的最外像素与文字实心笔画。
- [DropDownButton 探针](../scripts/windows/smoke_drop_down_button.py)通过浅色、深色、高对比度预览和应用减少动效四种模式。检查 32 DIP 触发器、4 DIP 菜单定位间距、单一有名称的 Button、Collapsed／Expanded、命令选择、禁用和 Escape 回焦。高对比度探针在同一帧检查文字、chevron 和边框。减少动效探针只采到背景起点与终点。[原 Button 探针](../scripts/windows/smoke_button_specimen.py)也通过。
- 格式检查、工作区 Clippy、12 项库测试、库与独立案例的文档构建均通过。仅构建 Button 与 DropDownButton 独立案例。工程 Gallery 通过编译检查。真实系统高对比度、系统动画开关、macOS 原生表现及菜单边界场景仍待复验。

旧版截图位于 `baseline/`，重构后截图和日志位于 `verified/`，Button 回归位于 `button-regression/`，均在本机 `target/drop-down-button-shared/` 下。

同一工作树后续单独加深了浅色静止态箭头。Windows 150% 原始像素对照中，箭头最深像素从 `#666666` 变为 `#565656`，按钮截图的差异只落在箭头内。本机对照图为 `target/drop-down-chevron-preview/comparison.png`。独立案例的浅色、深色、高对比度预览和应用减少动效探针均通过，格式检查、工作区 Clippy 与 12 项库测试通过。

### 2026-12-03 DropDownButton 菜单进出场

同一基准 `8071ad4` 加未提交的 DropDownButton 改动；Windows x64 10.0.26200、150% DPI、NSH 0.7.2。根据 [WinUI MenuPopupThemeTransition](controls/drop-down-button.md#菜单动效)接入 Menu popup presence 的 250 ms 裁剪揭示与 83 ms 线性淡出。NSH Windows 弹层根节点位移尝试未改变画面中的内容位置，故入场改为锚点一侧裁剪揭示；独立边框缩放及内容滑动未复现，chevron 仍为静态 SVG。

- 实际画面以原始物理像素采集，在菜单右侧内部 144 像素纵向条带上取样。旧实现的展开只采到 0／144 个白色像素，关闭只采到灰度 255／243。新实现从 71 个白色像素逐步到 106、122、131、137、142、144；关闭采到 254、252 等中间值。应用减少动效时只采到两个端点。取样时刻包含平台消息、绘制与截图延迟，不等同于配置的动画时长。
- [独立探针](../scripts/windows/smoke_drop_down_button.py)在四种模式通过，新增浅色展开方向、退场透明度及减少动效断言。最终证据位于本机 `target/drop-down-motion/final/`（两个 `*-menu-motion.json`），旧实现采样位于 `baseline/`。格式、workspace Clippy、12 项库测试、独立案例测试及 Rustdoc、Gallery 编译检查均通过；未构建或运行 Gallery。无依赖和公开 API 签名变化。
- 尚未验证贴边翻转的第一帧、快速反向、实际 Windows 系统设置、macOS 原生表现和官方窗口动效逐帧比对。

### 2026-12-03 DropDownButton 滑入与官方真实窗口对照

WinUI Gallery 3.0.4.0 在 Windows 150% DPI 实录：文字随面板下滑，菜单顶部固定裁剪，收起只有淡出。官方录制源为本机 `target/drop-down-motion/official-live/`（屏幕合成截帧，约 50–60 ms 采样间隔）。纯裁剪实现未移动文字；改用 NSH 原生 animated value 平移弹层内部面板，保留外部弹层定位和裁剪、Menu 退场与回焦。实际弹层 162 物理像素高，末项字形的最终原位匹配分数为 1.0，完整匹配的位移依次为 -81、-48、-32、-25、-19、-13、-9、-6、-3、-2、-1、0 像素（省略重复值）。退场截到 252／249／246 灰度后回到背景 243；应用减少动效时匹配字形的位移均为 0，背景也只取两个端点。

- 最终被测：`8071ad4` 加当前未提交 DropDownButton 工作树；Windows x64 10.0.26200、150% DPI、Segoe UI、NSH 0.7.2。`cargo build -p fluent-nsh-showcase --bin drop_down_button --locked --offline`、四模式独立探针、`cargo fmt --all --check`、workspace Clippy、12 项库测试与 showcase 测试、Gallery 编译检查、库和 showcase Rustdoc 均通过。未构建或运行工程 Gallery。锁文件未改。
- 新 [字形移动断言](../scripts/windows/smoke_drop_down_button.py)在旧纯裁剪可执行文件上失败（`menu text stayed in its final position during entry`），于最终实现通过。证据目录 `target/drop-down-motion/slide-final/`、`slide-final-frames/`、`reveal-regression/`；双栏慢放图 `official-vs-slide.gif`。采样间隔不同，非逐帧同步。
- 仍未单独复现 WinUI 的边框缩放或 Chevron AnimatedIcon；贴边翻转首帧、连续快速反向、真实系统偏好运行中切换和 macOS 原生尚未复验。

### 2026-12-03 DropDownButton 最小宽度对齐

同一基准 `8071ad4` 加未提交工作树，Windows x64 10.0.26200、150% DPI、NSH 0.7.2。按 WinUI `FlyoutThemeMinWidth` 96 DIP 内容宽度加两侧 1 DIP 描边，面板外宽最小 98 DIP；只保留官方的上下 2 DIP 面板内边距。实际三行短内容菜单从 168 px（112 DIP）变为 147 px（98 DIP），官方录制为 148 px（约 98.7 DIP，包含 DPI 舍入）。新定向断言在旧版可执行文件上失败（112.0 DIP wide, not 98.0），新实现通过。截图对比位于本机 `target/drop-down-width/final/width-comparison.png`。

首次回归的行选择探针在入场中读取 UIA 坐标、延迟后点击已移动的旧坐标失败；实测 Reply 行从 y=586 到 607，待行中心到达面板中心后点击选择成功。探针现在等待实际行位置到达，不再将过渡中的坐标用于最终态点击。四模式独立探针、fmt、workspace Clippy、12 项库测试及 showcase 测试、Gallery 编译检查、库和 showcase Rustdoc 均通过。未构建或运行工程 Gallery；触屏/手柄 240 DIP 最小内容宽度规则仍未实现。

### 2026-12-03 DropDownButton 官方 Flyout 描边

同一基准 `8071ad4` 加未提交工作树，Windows x64 10.0.26200、150% DPI、NSH 0.7.2。菜单改用 `SurfaceStrokeColorFlyout`（浅色 #0F000000、深色 #33000000，1 DIP；高对比度系统 WindowText、2 DIP），实色填充独立画在描边内缘；未改 Card 或 Dialog 描边。三行菜单常规外宽 98 DIP，高对比度 100 DIP，内容最小宽保持 96 DIP。

- 真实窗口四边取样：浅色最外层像素由 240 变为 229（内层仍 255），深色由 37 变为 26（内层仍 41）；高对比度由 1.5 物理像素覆盖变为 3 个完整白色物理像素。截图对比位于本机 `target/drop-down-border/border-comparison.png`。官方浅色实际截图的边缘因 Acrylic 和阴影合成呈约 219–231 灰度；本库仍无 Acrylic 和投影，不能声称像素完全一致。
- 新原生四边断言在旧版失败（`menu border is not the WinUI stroke`），修改后浅色、深色、高对比度预览及应用减少动效的独立探针通过（`target/drop-down-border/verified/`）。fmt、workspace Clippy、13 项库测试、showcase 测试、Gallery 编译检查、库与 showcase Rustdoc 通过；未构建或运行工程 Gallery。真实系统对比度主题、其他 DPI 与 macOS 原生效果未验证。公开 API 签名与依赖不变。

### 2026-12-03 DropDownButton 窗口内 Acrylic

同一基准 `8071ad4` 加未提交工作树，Windows x64 10.0.26200、150% DPI、NSH 0.7.2。系统 UISettings.AdvancedEffectsEnabled 返回 True；没有修改系统设置。菜单内层复用导航的 30 DIP 背景滤镜、浅深色着色及缓存噪点，提取到 `src/material.rs`；描边、宽度、滑入及退场不变。新案例 `--material-preview` 在蓝／紫色硬边上观察实际窗口像素，浅深色背景色保留但过渡平滑，高对比度预览全部回退纯黑。默认页面浅色菜单内部取样约 247–249，深色约 43–48。外沿仍为浅色 229、深色 26，高对比度为系统前景色 3 物理像素。

- 原生交互、描边、字形滑动、淡出、减少动效、三种材质预览全部通过，日志及取样 `target/drop-down-acrylic/final/`，原始截图对照 `material-comparison.png`。旧实色可执行文件被新的表面像素区间断言拒绝（255，而新浅色期望 244–252）。首次高对比度边框取样在亚像素滑动尚未停止时失败（第三像素 233），探针改为等待连续稳定原始帧，最终回归通过。fmt、workspace Clippy、13 项库测试、showcase 测试、Gallery check 和 Rustdoc 通过。
- 仅运行独立菜单案例，未构建或运行工程 Gallery；侧栏重构保留原有滤镜参数、噪点与判断路径，但未再次执行侧栏原生探针。实际关闭系统透明效果的回退、macOS 原生表现及不同 DPI 未实测；无系统 Desktop Acrylic 窗外模糊与独立投影。

### 2026-12-03 DropDownButton 独立案例主题切换

同一基准 `8071ad4` 加未提交工作树，Windows x64 10.0.26200、150% DPI、NSH 0.7.2。独立案例普通模式和 `--material-preview` 均提供 Dark theme 开关，复用 `FluentTheme::bind_appearance` 的响应式参数；高对比度时开关禁用，命令状态不重置。原生探针分别在同一个窗口内执行浅→深→浅，检查 UIA Toggle 状态、窗口底色、菜单描边与材质，并验证普通模式此前选择的 Reply 命令结果保持不变。全部通过，截图与日志位于 `target/drop-down-theme/verified/`，预览对照为 `target/drop-down-theme/theme-comparison.png`。fmt、workspace Clippy、13 项库测试、showcase 测试、Gallery 编译检查和 Rustdoc 均通过；未构建或运行工程 Gallery。macOS 原生未验证。

### 2026-12-03 DropDownButton 开合与焦点回归

基准 `49c8f31`，含工作树内的 DropDownButton 修复与菜单 ThemeShadow。Windows x64 10.0.26200、150% DPI、NSH 0.7.2。独立案例验证指针、Space、Enter、方向键与 UI Automation 展开后聚焦首项，展开后方向键移动、Escape 和选择后的回焦，以及重复 Expand／Collapse。触发器禁用且菜单受控时，Escape、命令选择与外部点击各请求一次关闭。调用方拒绝时维持展开，接受后菜单关闭。外部点击关闭时，背景复选框的状态保持不变。

旧提交二进制被新增的指针首项断言和轻关闭断言拒绝。受控回归复现夹具在旧提交上确认 Escape 与命令选择均未发送关闭请求。审核时的淡出帧灰度为 245–247，新的探针以同一次运行的全开和全关取样为参考，接受该过渡而仍拒绝无中间帧的阶跃。应用减少动效的探针确认即时开合。macOS 原生与触屏长按路径未验证。关闭态按 ↑ 的入口焦点由末项改为首项。

同一构建验证 ThemeShadow。面板完全展开后，在底边中央外侧 1、12 和 25 个物理像素取样，浅色由背景灰度 243 降至 214、227、238，深色由 32 降至 25、28、31。高对比度预览同一取样点与菜单关闭时一致。截图保存在 `target/drop-down-fix-verified/`，文件名以 `-shadow-settled.png` 结尾。

格式检查、workspace Clippy、14 项库测试、showcase 测试、Gallery 编译检查及 Windows 独立 DropDownButton、Button 探针均通过。

### 2026-12-03 DropDownButton 阴影随动与衰减

基准为 `49c8f31` 加工作树里的 DropDownButton 与 ThemeShadow 修改。对照官方 WinUI Gallery 3.0.4.0 与独立 `fluent-nsh-showcase` 菜单。环境为 Windows x64 10.0.26200、150% DPI、NSH 0.7.2、rustc 1.98.0。

- **入场和退场**。官方录像中阴影贴着向下移动的菜单底边。旧版在点击后约 102 ms 的一帧，最后一行字形仍高 33 px，实际底边附近无阴影，预定底边已暗 16 级。新版约 116 ms 的一帧，字形仍高 36 px，菜单当前底边外暗 30 级，预定底边外还是关闭态灰度。关闭取到阴影淡出的中间帧，应用减少动效时随面板即时切换。
- **浅色阴影**。在稳定底边中央向外 1／5／12／20／25 个物理像素，取相对关闭帧的灰度下降。官方为 28／24／14／4／1，旧版为 29／24／16／9／5，新版为 30／24／14／5／1。右边中央向外 1／5／12 px，官方 11／6／1，旧版 15／11／5，新版 10／6／1。
- **深色及高对比度**。新版深色在灰度 32 的案例背景上，底边下降 7／6／3／1／0，右边下降 3／1／0。官方深色菜单落在浅色样例背景上，底边前两点下降 53／46（背景灰度 249）。相对背景约为 21%／18%，新版约 22%／19%。高对比度预览的底边和右边取样都为零。
- **回归**。旧实现的原生帧重放无法通过随动及衰减断言。最终独立探针通过交互、三种主题、减少动效、材质及原地主题切换。格式检查、workspace Clippy 和 14 项库测试通过。原生帧与日志在 `target/drop-down-shadow-audit/`，最终取样位于 `final/`。
- **边界**。ThemeShadow 的现有调用者只有 DropDownButton。工程 Gallery 仅参与静态检查。本轮抽样覆盖默认朝下的菜单。贴边翻转、其它 DPI、真实系统高对比度／减少动效开关及 macOS 原生效果未复验。改动在工作树中。

### 2026-12-03 DropDownButton 左缘漏色

基准为 `49c8f31` 加工作树里的 DropDownButton 与 ThemeShadow 修改。Windows x64 10.0.26200、150% DPI、NSH 0.7.2。对照官方 WinUI Gallery 3.0.4.0 的独立菜单背板，将窗口内 Acrylic 和实色回退都延伸到 8 DIP 外圆角，保留 1 DIP 半透明 Flyout 描边及 2 DIP 高对比度系统描边。

- 深色窗口同坐标，菜单关闭时页面文字的 ClearType 边缘为 RGB (71, 146, 182)。打开旧菜单后，左缘第二个物理像素仍透出文字，最明显的像素为 (29, 29, 118)。打开新版后该位置为 (41, 41, 41)，左侧直线描边的两个物理像素均无可见蓝线。[修复前后原生截图](../target/drop-down-border-backdrop/comparison.png)
- 用相邻材质色与 WinUI 描边透明度核对四边。新版浅色最外像素灰度 232–233，官方对照的浅色直边代表样本为 225–231，二者背板不同。新版深色取样灰度 35–39，高对比度保持 3 个白色物理像素。原生探针沿左边缘扫描完整及部分覆盖的描边像素，旧版在 RGB (29, 29, 118) 失败，新版通过。
- 独立 Windows 探针通过交互、三种主题、减少动效、菜单阴影、材质和同窗主题切换。格式检查、workspace Clippy 和 14 项库测试通过。工程 Gallery 仅参与静态检查。实际关闭系统透明效果、其它 DPI 和 macOS 原生效果未复验。

### 2026-12-03 DropDownButton 桌面菜单行距

基准为 `49c8f31` 加工作树里的 DropDownButton 与 ThemeShadow 修改。Windows x64 10.0.26200、150% DPI、NSH 0.7.2、rustc 1.98.0。菜单项使用 WinUI 桌面窄版内边距（左／上／右／下 11／4／11／5 DIP）和外边距（左右 4 DIP、上下 2 DIP）。NSH 使用 18 DIP 正文行盒，单行合计 27 DIP，相邻行留 4 DIP。[官方模板](https://github.com/microsoft/microsoft-ui-xaml/blob/4c6485cd706a43ede492deb3a544ae6c39f74b5a/controls/dev/CommonStyles/MenuFlyout_themeresources.xaml#L252-L307)

- 稳定展开后用 UI Automation 读取三条命令的矩形。官方 WinUI Gallery 3.0.4.0 的行高为 40／41／41 px，节距 47／47 px，面板高 151 px。修正前分别为 45／45／45、51／51、162 px。修正后为 39／41／40、47／46、149 px。两个间隙共 13 px，与官方相同。旧二进制在新版探针的首行 45 px 断言处失败。[修正前尺寸](../target/drop-down-item-spacing/before-layout.json) · [修正后尺寸](../target/drop-down-item-spacing/final-layout.json)
- 独立 Windows 探针通过浅色、深色、高对比度预览、减少动效、交互、材质和原地主题切换。格式检查、workspace Clippy、14 项库测试、showcase 测试、Rustdoc、Gallery 编译检查及离线依赖审计通过。RustSec 缓存为 `05e4504`（2026-11-29），未在线刷新。此次对照覆盖 Windows 150% DPI 的单行桌面命令。其它 DPI、触控／手柄版及 macOS 原生效果未复验。

### 2026-12-03 DropDownButton 菜单项图标

基准为 `49c8f31` 加工作树里的 DropDownButton 与 ThemeShadow 修改。Windows x64 10.0.26200、150% DPI、NSH 0.7.2。独立案例仅给图标触发器的 Send、Reply、Reply all 命令加入装饰图标；文字触发器仍为纯文字。对照 [WinUI 模板](https://github.com/microsoft/microsoft-ui-xaml/blob/4c6485cd706a43ede492deb3a544ae6c39f74b5a/controls/dev/CommonStyles/MenuFlyout_themeresources.xaml#L336-L386)，使用 16 DIP 图标槽与 12 DIP 间距，文字列右移 28 DIP。

- 原生探针在浅色、深色和高对比度预览核对三种不同的图标轮廓、文字偏移、行尺寸及原有 UI Automation 名称；点击图标区域可选择命令，Escape 可收起并回焦。旧二进制在文字偏移断言失败；新二进制通过完整探针，包括减少动效、材质和原地主题切换。[浅色纯文字菜单](../target/drop-down-menu-icons/verified/light-text-trigger-flyout.png) · [浅色图标菜单](../target/drop-down-menu-icons/verified/light-icon-trigger-flyout.png) · [深色图标菜单](../target/drop-down-menu-icons/verified/dark-icon-trigger-flyout.png) · [高对比度预览](../target/drop-down-menu-icons/verified/contrast-icon-trigger-flyout.png)
- 格式检查、workspace Clippy、14 项库测试、showcase 测试、Rustdoc 和 Gallery 编译检查通过。未构建或启动工程 Gallery，未复验真实系统高对比度、其他 DPI 或 macOS。

### 2026-12-03 DropDownButton chevron 按压动效

基准为 `49c8f31` 加工作树里的 DropDownButton、ThemeShadow 与 chevron 修改，未提交。Windows x64 10.0.26200、150% DPI、NSH 0.7.2。对照 WinUI Gallery 3.0.4.0 原生窗口及[官方 AnimatedIcon 关键帧](https://github.com/microsoft/microsoft-ui-xaml/blob/4c6485cd706a43ede492deb3a544ae6c39f74b5a/controls/dev/AnimatedIcon/AnimatedVisuals/AnimatedChevronDownSmallVisualSource.cpp)。文字和图标两个触发器共用 12 DIP 固定盒；只移动内部箭头，未改 NavigationView 的静态 chevron，也未改公开 API。

- `python scripts/windows/smoke_drop_down_button.py --out target/drop-down-chevron-verified`：完整 Windows 原生探针通过。以同一槽内背景和箭头像素的对比度计算纵向重心：悬停位移不超过 0.003 DIP，按住约下移 1.89／1.91 DIP，松开两者均回弹至约 −0.75 DIP 后归位。快速点击先到达按下位置再回弹；Enter、Space 有相同反馈，↓ 可打开菜单但不移动箭头。应用减少动效预览只有按下／静止端点，无中间位移。仍通过三种主题、菜单开合、焦点、UIA、材质与原地主题切换检查。[文字轨迹](../target/drop-down-chevron-verified/email-actions-chevron-motion.json) · [图标轨迹](../target/drop-down-chevron-verified/more-actions-chevron-motion.json) · [减少动效轨迹](../target/drop-down-chevron-verified/reduced-email-actions-chevron-motion.json)
- [旧二进制](../target/drop-down-chevron-before/email-actions-chevron-motion.json) 按住仍没有位移，在新版探针的 1.875 DIP 断言处失败。中间版本的快速松开也被检出：NSH 响应式 effect 重跑会清除它拥有的续播任务，改由组件作用域持有后通过。
- `cargo fmt --all --check`、workspace Clippy（`--all-targets -- -D warnings`）、16 项库测试、showcase 测试、库与 showcase 的 Rustdoc 和 Gallery 编译检查通过；重建了独立 `drop_down_button` 二进制。未构建或启动工程 Gallery，未复验其他 DPI、真实系统减少动效切换和 macOS。

### 2026-12-05 HyperlinkButton

基准为 `a58e0b4` 加工作树里的 HyperlinkButton，未提交。Windows x64 10.0.26200、150% DPI、NSH 0.7.2、rustc 1.98.0。对照官方[主题资源](https://github.com/microsoft/microsoft-ui-xaml/blob/winui3/release/1.5-stable/controls/dev/CommonStyles/HyperlinkButton_themeresources.xaml)与[控件实现](https://github.com/microsoft/microsoft-ui-xaml/blob/winui3/release/1.5-stable/dxaml/xcp/dxaml/lib/HyperLinkButton_Partial.cpp)。

- **角色与盒**。四个用例在 UI Automation 里都是 `ControlType.Hyperlink`，盒高 32 DIP（±1）。浅色静止 (0, 62, 146)、悬停 (0, 20, 100)、按下 (0, 99, 190)、禁用 (155, 155, 155)；悬停填充 (234, 234, 234)。深色静止与悬停同为 (147, 225, 244)、按下 (76, 195, 255)。高对比度预览取系统高亮色，禁用取系统灰。[浅色](../target/windows-hyperlink/light.png) · [深色](../target/windows-hyperlink/dark.png) · [高对比度预览](../target/windows-hyperlink/contrast.png) · [按下（浅色）](../target/windows-hyperlink/press-light.png) · [按下（深色）](../target/windows-hyperlink/press-dark.png)
- **静止取官方 `Dark2`**。浅色 `#003E92`、深色 `#93E1F4`；悬停把浅色文字加深到 `#001464`、同时换背景（深色前景不变），按下浅色 `#0063BE`、深色 `#4CC3FF`。官方浅色是 `Dark2`→`Dark3`→`Dark1`，本库是 `#003E92`→`#001464`→`#0063BE`；按住时文字对填充约 5.0:1（浅色）、7.3:1（深色）。理由与偏差记在[控件文档](controls/hyperlink-button.md)。
- **过渡**。悬停后在链接左内边距内按 8 ms 间隔取样：243 → 242 @44 ms → 239 @65 ms → 237 @92 ms → 235 @104 ms → 234 @117 ms（含输入到首帧的延迟），与模板的 `BrushTransition Duration="0:0:0.083"` 对齐；减少动效轮没有任何中间样本，首个可见帧即 234。
- **交互**。点击计数链接 `Clicks: 0` → `1` → `2`，Enter 再 → `3`；勾选禁用后两个触发器 `enabled == false` 且点击不增；悬停 0.9 s 后 UIA 树里没有含目标域名的节点，确认没有 WinUI 之外的提示气泡。
- **破坏证据**。删悬停色 → `hovering draws the text (0, 62, 146), not (0, 20, 100)`；删按下色 → `pressing draws the text (0, 62, 146), not (0, 99, 190)`；深色悬停改成 `#4CC3FF` → `hovering draws the text (76, 195, 255), not (147, 225, 244)`；悬停填充改成 `CLEAR` → `hovering paints (243, 243, 243), not SubtleFillColorSecondary (234, 234, 234)`；删禁用样式 → `(0, 62, 146), not (155, 155, 155)`；去掉禁用态的填充覆盖 → `a disabled link paints a hover fill (234, 234, 234)`。删掉悬停文字色这一条在浅色下重新成立（悬停 `#001464` 与静止 `#003E92` 不同）。
- **一条无法构造的破坏**。"把 `duration` 改成恒定 83 ms"在减少动效下仍看不到渐变：定向实验（恒定 83 ms，分别以 `--light --reduced-motion` 与 `--light` 启动并采样）显示减少动效轮从页面色直接落到悬停色、没有中间样本，普通轮才有 `(242, 242, 242)`、`(238, 238, 238)` 等中间值，说明压制来自平台而不是本库那条分支，删掉它不改变可观察行为。教训：破坏必须打到能改变可观察行为的位置。
- **回归**。`cargo fmt --all --check`、workspace Clippy（`--all-targets -- -D warnings`）、16 项库测试、Rustdoc、`cargo check -p fluent-nsh-gallery` 通过；独立 `hyperlink_button` 探针四轮（浅色、深色、高对比度预览、减少动效）通过。
- **边界**。未构建或启动工程 Gallery，未加像素基线；未复验 macOS、其它 DPI、真实系统高对比度与减少动效开关；静止色用库内固定的强调蓝，未跟系统 `AccentPalette` 联动；macOS 与 Linux 上该控件尚未实现。`ButtonPadding`、`ControlCornerRadius` 的字面值与 `UnderlineVisibleResourceDirective` 的默认值仍未在源码里找到。

### 2026-12-05 HyperlinkButton 审核修复

基准为 `8c6bbd1` 加工作树修复。Windows x64 10.0.26200、150% DPI、NSH 0.7.2。

- 独立案例的浅色、深色、高对比度预览与减少动效四轮均通过。Tab 跳过禁用链接并显示焦点环。Enter 和 Space 的首次按下和重复按下均不计数，每次匹配的松键只计数一次。按住时失焦，或禁用后恢复并重新聚焦，均不补触发。指针按住后禁用再松开时计数保持不变。启用的链接通过 UI Automation Invoke 计数一次，禁用态没有 Invoke 模式。
- 使用同一探针单独运行旧版的鼠标和键盘用例。按住后禁用再松开时旧版计数由 1 加到 2。Enter 首次按下时旧版计数由 2 加到 3，两个新增断言均检出回归。
- 高对比度预览在独立 `#202020` 底色上确认静止青色、悬停白色、按下黄色、禁用灰色，四态均透出底色。[高对比度预览](../target/windows-hyperlink-review-fix/contrast.png) · [浅色](../target/windows-hyperlink-review-fix/light.png) · [深色](../target/windows-hyperlink-review-fix/dark.png)
- 格式检查、workspace Clippy（`--all-targets -- -D warnings`）、16 项库测试、showcase 测试、Rustdoc 与 Gallery 编译检查通过。工程 Gallery 未构建或启动。真实 Windows 高对比度主题、其他 DPI、macOS 和浏览器实际启动未复验。

### 2026-12-05 RepeatButton

基准为 `6448fd9` 加工作树里的 RepeatButton，未提交。Windows x64 10.0.26200、150% DPI、NSH 0.7.2、rustc 1.98.0。对照官方 [RepeatButton](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.primitives.repeatbutton?view=windows-app-sdk-2.0)、[Delay](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.primitives.repeatbutton.delay?view=windows-app-sdk-2.0) 与 [Interval](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.primitives.repeatbutton.interval?view=windows-app-sdk-2.0) 的默认值 250 毫秒。

- **角色与盒**。四个按钮在 UI Automation 里都是 `Button`，盒高 32 DIP（±1），与 `fluent_button` 的 Default 外观一致。[浅色](../target/windows-repeat-button/light.png) · [深色](../target/windows-repeat-button/dark.png)
- **默认节奏**。按下帧即计数 1，此后采样序列 `(0.05, 1) … (0.25, 1) (0.31, 2) … (0.79, 4) … (1.06, 5) (1.21, 5)`：第二次激活出现在按下后约 0.31 s，间隔稳定在约 0.25 s，1.2 s 内共 5 次。官网示例的 500／100 节奏在 1.2 s 内 8 次。
- **一处按测量修正的实现**。首轮实现把 `Interval` 直接在 `Delay` 回调里起表，实测第二次激活落在 0.53 s，比 `Delay` 晚一整拍——因为 `set_interval` 的第一次触发在一个间隔之后。改成到点先激活一次再切 `Interval` 后，第二次激活回到 0.31 s，间隔仍为 0.25 s。
- **停止**。松开后计数冻结；按住 0.6 s 后把指针移出按钮，计数同样冻结；勾选禁用后按住不计数。
- **键盘**。点击按钮后焦点在按钮上，按住 Space 的计数由 1 升到 4（第一次立即触发，随后约每 250 ms 一次），松开停止；系统按键自动重复不重启计时器。基类 `ButtonElement` 本身不提供键盘方法，监听挂在外层包装视图上，靠键事件冒泡生效。
- **破坏证据**。删 `on_press_down` 的 `start()` → `holding the button 80 ms reported 0 presses, not 1`；删 `on_press_up` 的 `stop()` → `the second press arrived at 0.05 s`（泄漏的计时器污染了下一个按住用例的基线，探针在更早的断言处就报错）；`REPEAT_INTERVAL_MS` 改 1000 → `holding 1.2 s reported 2 presses, fewer than 4`；删键盘的 `key_start()` → `holding Space reported 1 presses, the same 1 as before it`；去掉 `Delay` 节拍上的那次激活 → `the second press arrived at 0.59 s`。五条全部在旧行为上失败。
- **回归**。独立 `repeat_button` 探针浅色三轮、深色一轮全部通过。
- **边界**。探针用 `WM_LBUTTONDOWN`／`WM_MOUSEMOVE` 注入，未用真实指点设备或触控；"移出后移回不恢复重复"未覆盖；macOS 与 Linux 未实测；高对比度沿用 Button 规则，没有单独取样。

### 2026-12-05 RepeatButton 审核修复

基准为 `9bb809b` 加工作树修复。Windows x64 10.0.26200、150% DPI、NSH 0.7.2。用 `cargo build --locked --offline -p fluent-nsh-showcase` 分别构建 `--bin repeat_button` 和 `--bin button`；未构建或启动工程 Gallery。

- [RepeatButton 探针](../scripts/windows/smoke_repeat_button.py)浅色、深色和高对比度预览全部通过。默认节奏保持按下即报，之后约每 250 ms 重复；500／100 毫秒的实例在 1.2 s 内报告 8–9 次。真实桌面指针从边界内侧约 2 DIP 移到外侧约 2 DIP 后停止、移回不续播；按钮内移动 12 DIP 不打断。
- Windows 键盘消息覆盖 Space／Enter 的按住与松开、系统按键自动重复、Tab 失焦与重新聚焦，以及两个激活键交替按下时的归属。用 UIA Toggle 在不点击、不主动移焦的情况下禁用；指针、键盘原长按均停止，且重新启用或收到自动重复消息不补触发。UIA Invoke 在启用时仅回调一次，在禁用时不触发。
- 浅色和深色以填充取样确认指针与 Space 按下反馈；高对比度预览以黑底上的黄字取样确认。针对普通 Button 的[独立探针](../scripts/windows/smoke_button_specimen.py)也通过，覆盖 Default／Accent／Subtle、配色、交互、过渡和响应式名称。
- 用同一探针对旧版 `9bb809b` 单独运行六项负对照。旧版在越界、运行中禁用、Tab 失焦时继续计数，Invoke 不计数，第二个键抢占后另计一次，Space 长按时不显示按下反馈。[负对照输出](../target/repeat-button-fix/old-results.txt)
- 格式检查、workspace Clippy（`--all-targets -- -D warnings`）、16 项库测试、库 Rustdoc（`-D warnings`）与差异空白检查通过。未使用真实系统高对比度主题，未实测其他 DPI、macOS、Linux、物理触控／笔设备。

### 2026-12-05 ToggleButton

基准为 `6448fd9` 加工作树里的 ToggleButton，未提交。Windows x64 10.0.26200、150% DPI、NSH 0.7.2。对照官方[主题资源](https://github.com/microsoft/microsoft-ui-xaml/blob/winui3/release/1.5-stable/controls/dev/CommonStyles/ToggleButton_themeresources.xaml)与[控件实现](https://github.com/microsoft/microsoft-ui-xaml/blob/winui3/release/1.5-stable/dxaml/xcp/dxaml/lib/ToggleButton_Partial.cpp)。新增 `fluent_toggle_button`、`fluent_toggle_button_with`、`fluent_toggle_icon_button`，建立在 NSH 的 `Toggle` 之上。

- **角色与盒**。六个用例在 UI Automation 里都是 `ControlType.Button` 且各自唯一；`Bold`、`Italic`、`Underline`、`Pin to top` 的 `ToggleState` 为 Off/On，两个禁用项为 Off/On 且 `enabled == false`；盒高 32 DIP（±1）。
- **取值**。浅色未选中静止 251、悬停 246、按下 245，选中 (0,103,192)、(24,117,197)、(49,131,203)；按下字色 (93,93,93)（未选中）与 (193,218,239)（选中）。深色未选中 45／50／39，选中 (76,194,255)、(72,178,233)、(67,162,210)，按下字色 (33,81,105)。高对比度预览未选中黑底白字、选中 `Highlight` 黄底黑字、悬停的选中项反转为白底黑字。[浅色](../target/windows-toggle-button/light.png) · [深色](../target/windows-toggle-button/dark.png) · [高对比度预览](../target/windows-toggle-button/contrast.png) · [减少动效](../target/windows-toggle-button/reduced-motion.png)
- **初版动效**。探针检查了悬停时的填充中间帧与减少动效时的瞬切，未采集实际切换的中间帧。初版描边随填充过渡的问题已在下方修复。
- **交互**。`Bold` 点击后读回 `Bold: on`、再点回 `off`；`Pin to top` 走 on → off → on；按下后把指针移出到客户区左上再松开，状态不变；Tab 到 `Underline` 后 `Space` 切换为 on、`Enter` 切回 off；点击两个禁用项状态不变；勾选 `Disable Pin to top` 后该开关 `enabled == false` 且已选状态保留，取消勾选后恢复可切；对 `Italic` 调用 UI Automation `Toggle()` 后读回 `Italic: on`，再切回 `Italic: off`。
- **回归**。`cargo fmt --all`、workspace Clippy（`--all-targets`，0 条警告）、20 项库测试、Rustdoc（`-D warnings`）、`cargo build -p fluent-nsh-showcase --bin toggle_button` 与独立 `toggle_button` 探针四轮（浅色、深色、高对比度预览、减少动效）通过。工程 Gallery 未构建或启动。

#### ToggleButton 双向切换动画复验

基准 `6448fd9` 加未提交的 ToggleButton 实现与动效修改。Windows x64 10.0.26200、150% DPI、Segoe UI、NSH 0.7.2，rustc 1.98.0。用已安装的官方 WinUI Gallery 3.0.4.0 比对浅色文本 ToggleButton，按住鼠标至按下色稳定后在按钮内松开。源码对照 [ToggleButton 模板](https://github.com/microsoft/microsoft-ui-xaml/blob/6218d50ca186b6bbdd84c483be0845f7f4f11bfc/controls/dev/CommonStyles/ToggleButton_themeresources.xaml#L180-L304)及[合成过渡实现](https://github.com/microsoft/microsoft-ui-xaml/blob/6218d50ca186b6bbdd84c483be0845f7f4f11bfc/dxaml/xcp/components/comptree/SharedTransitionAnimations.cpp#L100-L139)：只过渡背景颜色；描边与填充范围随状态即时更新。鼠标仍在按钮内时，释放的目标色是新状态的悬停色。

取消选中时，官方采到内部 `(49,131,202)` 保持蓝色、描边已回到浅灰 `(229,229,229)`；之后内部经过中间色，描边不动。[官方逐帧取样](../target/toggle-official.json)。旧本地程序在同帧采到内部 `(144,186,223)`、描边 `(157,190,219)`，新探针报 `border cross-faded`。修复后，浅色内部从 `(49,131,203)` 经 `(143,186,223)` 到 `(246,246,246)` 时，描边已经稳定为 `(222,222,222)`。这是同一窗口内的采样对照；两端描边值差异来自描边实现及取样位置，输入到采集的时间不能直接用来测量过渡时长。

`cargo test -p fluent-nsh --lib`（20 项）、`cargo build -p fluent-nsh-showcase --bin toggle_button`、目标 Clippy（`-D warnings`）、`cargo fmt --all --check`、`git diff --check`，以及 [Windows 独立探针](../scripts/windows/smoke_toggle_button_specimen.py)均通过。探针在浅色和深色下捕获两个切换方向的中间帧并检查取消选中的描边瞬切；减少动效轮两个方向都只有起、终颜色，高对比度轮验证静止颜色。[浅色](../target/windows-toggle-button-motion/light.png) · [深色](../target/windows-toggle-button-motion/dark.png)。无公开 API 变更；工程 Gallery 未构建或启动，macOS 未复验，未断言和 WinUI 每帧的颜色完全相同。
- **边界**。未加像素基线；未复验真实系统高对比度与减少动效开关、其它 DPI 和 macOS；强调色固定为 Windows 默认值，未跟系统 `AccentPalette` 联动；不支持 WinUI 的第三态 indeterminate。

#### ToggleButton 审核回归

基准为 `2f0adf4` 加本次修复，Windows x64、150% DPI、NSH 0.7.2、rustc 1.98.0。独立探针分别向聚焦的图标按钮发送 Space、Enter 的按下、重复按下和松键，核对 `ToggleState` 与应用回调计数：前两阶段不变，每次松键只产生一次切换；按住 Space 离开并重新进入焦点后再释放不切换。给原生 `ToggleGroup` 动态禁用时，已选子钮保留 On 且忽略点击，填充与直接禁用的已选按钮一致，外缘不再绘制填充或描边；恢复后可再次切换。

高对比度预览采到选中悬停填充和侧边同为 `(255,255,255)`，按下同为 `(0,0,0)`。预览下 ButtonFace 和 HighlightText 都是黑色，库测试使用不同的值单独锁定这两个令牌，以确认按下确实取 HighlightText。`cargo test -p fluent-nsh --lib --locked`（20 项）、独立示例构建、目标 Clippy（`-D warnings`）和 [Windows 独立探针](../scripts/windows/smoke_toggle_button_specimen.py)四轮（浅色、深色、高对比度预览、减少动效）通过。未构建或运行工程 Gallery，未验证 macOS。

### 2026-12-05 SplitButton

基准为 `6448fd9` 加工作树里的 SplitButton 与独立案例，未提交。Windows x64 10.0.26200、150% DPI、NSH 0.7.2、rustc 1.98.0。对照官方[控件实现](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/SplitButton/SplitButton.cpp)、[默认模板](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/SplitButton/SplitButton.xaml)与[主题资源](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/SplitButton/SplitButton_themeresources.xaml)。

- **盒与缝**。主半文字为「Green」时整体 97.33 × 32 DIP，次半 34.67 DIP，分隔线 1 物理像素宽、取 `#dedede`；左、右外描边同为 `#dedede`。浅色静止填充 251、悬停 246、按下 245，与按钮同一套 `ControlFillColor` 合成结果。[浅色](../target/windows-split-button/light.png) · [菜单展开](../target/windows-split-button/menu.png) · [深色](../target/windows-split-button/dark.png) · [高对比度预览](../target/windows-split-button/contrast.png)
- **两半独立**。悬停主半只点亮主半，悬停次半只点亮次半；按住次半期间主半保持 251，松开后菜单展开且两半同时为 245。展开态点外部只收起菜单，主半计数不变。
- **主半与菜单**。点击主半后计数 0 → 1、句子颜色不变、菜单保持关闭；菜单选 Orange 后标签、句子与「Applied」同步更新、菜单关闭。菜单 8 行、左沿与触发器对齐、首行距触发器 8.67 DIP（4 DIP 偏移加 5 DIP 行内缩）、行高约 27 DIP。
- **键盘**。Space 执行主半（计数 → 1）；F4 展开 8 行并报 `Expanded`，Escape 收起并回焦；Alt+Down 同样展开。Alt 组合必须用真实按键注入，post 的 `WM_KEYDOWN` 不带 ALT 上下文。
- **缺陷与修复**。首版把可聚焦的 wrapper 直接当作菜单锚点，菜单打开后同一帧被取消（`OpenChange(false, Cancel)`），探针在等待行数时超时。改成由无焦点的外层视图作锚点、`anchored_menu` 单独接收 `focus: ElementRef` 后恢复；`drop_down` 同步走这条路径，原探针仍通过。另一种变体（wrapper 不可聚焦）也能打开菜单，说明问题在锚点可聚焦，与动画或布局无关。
- **禁用**。禁用副本报 `enabled=false`、Tab 跳过、两次点击都不计数；平台的 `IsKeyboardFocusable` 仍为 true，与 NSH 其他按钮一致。
- **破坏证据**。把高度改成 36 DIP → `the control is 36.0 DIP tall`；删掉 wrapper 的 `.disabled(disabled)` → `the disabled split button reports enabled`。两条都实测。
- **回归**。`cargo fmt --all --check`、库与 showcase 的 `cargo clippy --all-targets -- -D warnings`、16 项库测试、`cargo build -p fluent-nsh-showcase --bin split_button` 与三轮探针（浅色、深色、高对比度预览）通过。未加控件单测，交互由探针断言。
- **边界**。未构建或启动工程 Gallery，未复验 macOS、其它 DPI、真实系统高对比度主题与减少动效开关；触屏的跨列按下态与 `ToggleSplitButton` 未实现。

#### SplitButton 审核修复复验

基准 `72d3cb1` 加工作树中的修复。Windows x64、150% DPI、NSH 0.7.2。构建独立案例后运行 `python scripts/windows/smoke_split_button.py --touch --out target/split-button-fix/final`。

- **UIA 与键盘**。旧版的 Invoke 报 `Unsupported Pattern`，Expand 失败，Enter 和 Space 按下即计数。修复后 Invoke 只增加一次主操作计数，Expand／Collapse 只开关菜单；禁用副本拒绝这些操作、Tab 跳过。Enter 和 Space 按住或重复均不计数，松键各执行一次；Space 中途失焦再回焦后松开不执行。菜单关闭后焦点返回触发器。
- **指针与触摸**。平级锚点把触发器移出 NSH ContextMenu 的长按监听路径。Windows 触摸注入在两半分别按住至少 750 ms；按住时只有当前半边变色，既不执行主操作也不展开。松手后主半执行一次、次半仅展开；关闭后控件回到静止状态。未用实体触屏复验。
- **颜色与共享控件**。在句子的实际文字区域检查浅色及深色绘制像素；选 Orange 后，计数不变，标签和句子均更新，高对比度预览检查描边。[展开菜单](../target/split-button-fix/final/menu.png) · [实际应用橙色](../target/split-button-fix/final/applied.png)。[DropDownButton 探针](../scripts/windows/smoke_drop_down_button.py)和 [HyperlinkButton 探针](../scripts/windows/smoke_hyperlink.py)均通过：前者覆盖共享弹层、受控禁用、材质与减少动效，后者覆盖共用键盘匹配规则。
- **工程检查**。格式、库与 showcase 的 Clippy、16 项库测试、独立 showcase 构建与库 Rustdoc 通过。Showcase Rustdoc 未完成：单独重跑等待另一 Cargo 任务持有的锁，随后取消。
- **边界**。未构建或启动工程 Gallery。未复验 macOS、真实系统高对比度、其它 DPI、SplitButton 受控拒绝开关和按住时动态禁用。
- **分隔线预览**。上述探针在 1 DIP 时运行；最终宽度调为 1.5 DIP，颜色和高度不变。只重新构建独立案例并拍摄[浅色预览](../target/split-button-1.5dip-preview.png)，未重跑测试。

### 2026-12-06 ToggleSplitButton

初版为 `27b312c`（基于 `7a374b0`），下文包含该版本和未提交的复审核修。Windows x64 10.0.26200、150% DPI、NSH 0.7.2、rustc 1.98.0。对照官方 [ToggleSplitButton 实现](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/SplitButton/ToggleSplitButton.cpp)、[自动化 peer](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/SplitButton/ToggleSplitButtonAutomationPeer.cpp)、[默认模板](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/SplitButton/SplitButton.xaml) 与 [Gallery 的 ToggleSplitButton 页](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/ToggleSplitButton/ToggleSplitButtonPage.xaml)。

- **盒与勾选外观**。整体 32 DIP 高，主半按内容、次半 35 DIP；勾选时两半同取强调色。浅色静止 `(0, 103, 192)`、悬停 `(24, 117, 197)`、按下 `(49, 131, 202)`，与库内 Accent Button 同源；勾选按下保留强调描边，菜单展开时两半按下且描边透明；分隔线在强调色上取 `#37000000`。[浅色已应用](../target/windows-toggle-split-button/applied.png) · [菜单展开](../target/windows-toggle-split-button/open.png) · [深色](../target/windows-toggle-split-button/dark.png) · [高对比度预览](../target/windows-toggle-split-button/contrast.png)
- **切换**。点击主半一次切到 Off，说明文字变为「ToggleSplitButton: unchecked, no list.」；再点一次回到 On。首次点击后指针仍悬停，填充回到未选的 246，而不是 251；探针先移开指针再断言静止色。点次半只展开菜单，勾选不变。
- **菜单与文本**。选择「Roman numerals list」后，说明变为「checked, Roman-numeral list.」，菜单关闭、焦点回到按钮。由于 NSH 的编辑框是纯文本，原文与列表预览分离；关闭／开启格式和更换样式后，用 UIA 验证原文（包括 `mix. `、`• ` 和末尾换行）未被改写。Gallery 的 Flyout 是两个并排按钮，本库复用共享锚定菜单，因此呈现为两行菜单项。
- **键盘**。Space／Enter 按住不切换，松键切换一次；按住期间注入三次自动重复，`ToggleState` 不变；F4 只展开菜单、不切换勾选；Escape 关闭并把焦点送回按钮。恢复重构时遗漏的展开快捷键修饰符过滤；普通 SplitButton 探针核对 Ctrl+F4、Shift+F4 不展开，F4、Alt+Down 仍可展开。
- **无障碍**。UIA 节点为 `Button`，名称「Bullets」，`ToggleState` 跟随勾选，`ExpandCollapse` 可用；设置 `pressed` 后平台不再提供 `InvokePattern`。`TogglePattern.Toggle` 只切换勾选，不调用 `press`，与 WinUI 的 `ToggleSplitButtonAutomationPeer` 一致。探针断言 Invoke 报 `Unsupported Pattern`、Toggle 前后点击计数不变，而 Space 松开计数恰好加一。
- **深色与高对比度**。深色强调色 `(76, 194, 255)`；高对比度预览静止为黄色填充、黑前景、白描边。勾选态悬停用系统 `ButtonText` 填充与 `ButtonFace` 前景，按下交换；键盘按住时两半都换前景，避免次半箭头与背景同色。探针在悬停和按住 Space 时分别取样两半背景与图标。
- **实现修正**。首轮探针把断言写进 `eventually` 的回调，`eventually` 不捕获 `AssertionError`，第一次读到的旧树直接终止用例。改为返回布尔的谓词后通过。另修正了两处断言：点击后指针仍在按钮上，应期望悬停色；键盘用例在菜单已选罗马数字后仍期望「bulleted list」。还修了一处实现缺陷：`group_hover`／`group_active` 把填充色按构建时的勾选态固化为值，勾选后再取消勾选，悬停仍残留强调色；改为动态闭包后，未勾选悬停回到 `246`，探针加入该断言。分隔线也有同类问题：它原本是两半之间的独立视图，`#37000000` 直接叠在页面上，勾选时呈现为灰色；官方模板的 `PrimaryBackgroundGrid` 横跨主半与分隔线列，因此改为先铺当前强调填充、再叠半透明令牌，主半悬停／按下／展开时底色跟随，探针按合成结果 `(0, 81, 151)`／`(60, 152, 200)` 断言。随后发现分隔线作为独立全高视图会越过两半上下 1 DIP 描边，在填充上方露出一小截；把它移到主半填充内部（绝对定位在右沿）后，分隔线随填充起止，不再穿出按钮轮廓。探针新增 `divider_within_fill`，比较分隔线与相邻填充的首末可见行。
- **取消勾选白闪**。分隔线颜色原先随勾选信号瞬时切换：取消勾选后的第一帧，`#DEDEDE` 已经压在仍在退场的强调填充上（120 fps 抓帧为 `(217, 230, 235)`，同帧填充 `(28, 120, 198)`），视觉上是一道白线闪一下。把分隔线颜色改为与填充相同的 83 ms 线性过渡后，同一阶段填充 `(27, 118, 199)` 时分隔线为 `(18, 90, 152)`，随后两者一起落到 `(222, 222, 222)`／`(246, 246, 246)`；A/B 抓帧保存在 `target/divider-flash/`（`flash_old.mp4`、`flash_fixed.mp4`）。减少动效时过渡时长为 0，直接切换。复审后探针在 Space 松开后采同一帧的填充与分隔线，要求实际看到过渡帧；仅移除分隔线的过渡会失败，实测报 `near-white divider flashed over blue: stroke=(222, 222, 222), background=(49, 131, 203)`。
- **回归**。复审执行 `cargo fmt --all --check`、`cargo test -p fluent-nsh --lib --locked`（32 项）、`cargo test -p fluent-nsh-showcase --bin toggle_split_button --locked`（1 项）、库和 showcase 的 `cargo clippy --all-targets --locked -- -D warnings`、两个 split button 案例的构建和 Windows 探针。两套完整 Windows 探针在控件修正后通过。最终补上列表预览的主题前景色后，重跑完整 ToggleSplitButton 探针时未能激活前台窗口；改用 UIA 聚焦和窗口抓帧，复验最终代码的分隔线过渡、深色与高对比度键盘按住画面通过。[罗马数字预览](../target/windows-review-toggle-split-fix/applied.png) · [高对比度按住 Space](../target/windows-review-toggle-split-fix/contrast-space-held.png)。库 Rustdoc 在初版通过，未在复审改动后重跑。
- **边界**。未构建或启动工程 Gallery；未复验 macOS、其它 DPI、真实系统高对比度主题、减少动效、触摸长按与受控 `open` 拒绝；勾选为布尔受控，不做 WinUI 之外的三态；Gallery 的 Flyout 内容按本库菜单模型改写。

### 2026-12-05 CheckBox

初版为 `a75d6cb`。Windows x64 10.0.26200、150% DPI、NSH 0.7.2、rustc 1.98.0。对照官方[主题资源](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/CommonStyles/CheckBox_themeresources.xaml)与[动画源](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/AnimatedIcon/AnimatedVisuals/AnimatedAcceptVisualSource.cpp)。独立样张 `showcase/src/bin/checkbox.rs` 与探针 `scripts/windows/smoke_checkbox_specimen.py`。

- **几何**。UI Automation 里两态行盒 226×48 物理像素，即 150.7×32 DIP（`CheckBoxHeight`）；标记格 30 px，即 20 DIP（`CheckBoxSize`）。260 DIP 容器里的长标签行宽 390 px，即 260 DIP，高 90 px，即三行文字；标记在行内垂直居中，文字顶部对齐。此前 `.self_start()` 让行取 max-content、不按容器换行的问题，用 `min-width:120` + `max-width:100%` + `align-self:flex-start` 修正。
- **颜色**（浅色页 #F3F3F3 上取色）：未选静止 237（`ControlAltFillColorSecondary` 2.4% 黑）、悬停 229（`Tertiary`）、按下 220（`Quarternary`），探针断言三层严格递减；选中填充 (0, 103, 192)。悬停与按压只加深标记框，行本身没有背景。深色下禁用填充 67、勾 166，与按钮文档的合成公式一致。
- **动画**。点击未选框后连拍：第一帧还没有墨迹，随后出现部分勾，静置后白墨迹 28 像素；点击已选框，三帧内墨迹回落到 0。画入 19 帧 316.7 ms、抹除 4 帧 66.7 ms、缓动 `(0.55,0,0,1)` 与 `(0.167,0.167,0.833,0.833)` 来自 Lottie 标记表与实现配置；屏幕采样包含输入派发与 `PrintWindow` 的延迟，只用于证明“有中间帧”，不用于测时。`--reduced-motion` 轮点击后三帧都是 28，没有中间值。
- **交互**。两态点击在 `unchecked` 与 `checked` 之间切换并同步状态文字；两次 `Cycle value` 之后进入 `Indeterminate` 且文字变 `Mixed`，再点击复选框请求 `Checked`；三个禁用标记在 UI Automation 里 `enabled == false`，点击后状态不变。混合态没有过渡（官方 Lottie 也没有从 `Indeterminate` 出发的段），探针按离散切换验收。
- **高对比度预览**。页面 #000000，未选描边取到 ButtonText（最亮 255），禁用选中填充 #C0C0C0（GrayText），勾取 WindowColor。此前禁用混合勾沿用 `AccentFillColorDisabled` 会与黑底同色，已改为 GrayText。
- **回归**。`cargo fmt --all --check`、workspace Clippy（`--all-targets -- -D warnings`，含 Gallery 的编译检查）、21 项库测试、库的 Rustdoc 通过（`cargo doc -p fluent-nsh --no-deps`；showcase 各 bin 的 rustdoc 在本机未跑通，未计入）；独立 `checkbox` 样张的浅色、深色、高对比度预览与减少动效四轮探针通过。[浅色](../target/windows-checkbox-specimen/light.png) · [深色](../target/windows-checkbox-specimen/dark.png) · [高对比度预览](../target/windows-checkbox-specimen/contrast.png) · [减少动效](../target/windows-checkbox-specimen/reduced-motion.png)
- **边界**。未构建或启动工程 Gallery；未复验真实系统高对比度与系统动画开关、其他 DPI、macOS；勾是按官方容器变换折算出的直线段近似（圆头、1.225 DIP），不是逐帧贝塞尔路径。

#### CheckBox 审核修复复验

审核修复 `2e2aaf5` 与主线 `0277a00` 合并后，重新构建独立样张：`cargo build -p fluent-nsh-showcase --bin checkbox --locked`；运行 [Windows 探针](../scripts/windows/smoke_checkbox_specimen.py)：`python scripts/windows/smoke_checkbox_specimen.py --out target/windows-checkbox-review`。

浅色、深色、高对比度预览与减少动效四轮均通过。探针在勾刚开始画入时切到混合态，核对早期与稳定后的标记像素相同；画入与抹除都采到部分勾，减少动效轮直接落位。深色静止未选框核对黑色 `#19000000` 叠层；高对比度的悬停混合框核对 Highlight 描边与横线、HighlightText 填充。UIA 确认 Space 取消选中、`Toggle()` 重新选中，三个禁用标记提示禁用且点击不改变状态。

格式、workspace Clippy（`--all-targets -- -D warnings`）、28 项库测试、库 Rustdoc（`-D warnings`）和 Git 差异检查通过。Gallery 仅做编译检查，未构建二进制或启动。截图见[浅色](../target/windows-checkbox-review/light.png)、[深色](../target/windows-checkbox-review/dark.png)、[高对比度预览](../target/windows-checkbox-review/contrast.png)与[减少动效](../target/windows-checkbox-review/reduced-motion.png)。

### 2026-12-06 ComboBox

对照官方 [ComboBox 主题资源](https://github.com/microsoft/microsoft-ui-xaml/blob/main/controls/dev/ComboBox/ComboBox_themeresources.xaml)与本机 Windows App SDK 1.8 的 `Themes/generic.xaml`（`DefaultComboBoxStyle` 34551、`DefaultComboBoxItemStyle` 34849）。独立样张 `showcase/src/bin/combo_box.rs`（720 × 900，150% DPI），探针 [smoke_combo_box_specimen.py](../scripts/windows/smoke_combo_box_specimen.py)，截图在 `target/windows-combo-box-specimen/`。

- **几何**。UIA 里字段 300 × 48 物理像素，即 200 × 32 DIP（`ComboBoxMinHeight`）；右侧箭头列 38 DIP、箭头 12 DIP，行高 32 DIP、行外边距 5/2、内边距 11/5/11/7，弹层圆角 8 DIP（`OverlayCornerRadius`）。
- **交互**。三个字段在 UIA 里都是 `ControlType.ComboBox`，名称取 `header`，字段内 Text 依次显示 `Blue`、`Calibri`、`11`。指针点开 Colors 后列表出现 Green/Yellow 等四项，点 Green 后字段与 100 × 30 色块同时变绿（取色与 `(0,128,0)` 相差 ≤ 6）；键盘从字段按 Down 打开、再按 Down 高亮 Red、Enter 取值，字段显示 Red；Font 选 Arial、Font Size 选 36 均回写；Esc 关闭列表且值保持 Red。UIA 未暴露 ValuePattern，探针以字段内 Text 作为读屏所见值。
- **颜色**。字段静止 `ControlFillColorDefault`、悬停 `Secondary`、按下 `Tertiary`，行选中与悬停 `SubtleFillColorSecondary`、按下 `Tertiary`，选中 Pill 用强调色，箭头 `TextFillColorSecondary`；这些令牌到像素的合成与按钮/复选框文档的公式一致。深色下字段 #2C2C2C 附近、弹层略亮 1 级，Pill 与文字保持对比；高对比度预览里字段四边与箭头为 ButtonText 白、Pill 取高亮色。修复记录：高对比度初版只有一条灰底边，改为 `p.ink` 后四边闭合。
- **动画**。参考 [WinUI SplitOpenThemeAnimation](https://github.com/microsoft/microsoft-ui-xaml/blob/main/dxaml/xcp/dxaml/lib/ThemeAnimations.cpp#L653-L683)，从所选行周围已有高度、不透明的可见带开始，250 ms 内让上下裁剪边同速外移；桌面收起不播动画，减少动效时跳过入场裁剪。行按下 Pill 167 ms 缩到 0.625；颜色切换即时。
- **回归**。`cargo fmt --all --check`、workspace Clippy（`--all-targets -- -D warnings`）、`cargo test --workspace`、`cargo doc -p fluent-nsh --no-deps`（`RUSTDOCFLAGS=-D warnings`）、`cargo build --workspace --bins` 均通过；`cargo deny --offline check` 报 advisories/bans/licenses/sources 全 ok。在线 `cargo deny check` 因本机无法连接 github.com 取 advisory-db 而失败，与代码无关。
- **边界**。未构建或启动工程 Gallery（只做编译检查，遵循“不跑 gallery”的约定）；未实现可编辑（`IsEditable`）变体，Gallery 第三例在样张里改为选择式并在文档记录；弹层不按窗口剩余空间收缩，窗口过矮时会伸出窗外；展开位置在选中行靠近窗口顶边时被 NSH 夹到窗口顶（WinUI 会滚动列表内容保持选中行对齐）；未复验真实系统高对比度与动画开关、其它 DPI、macOS。
- **展开位置**。按 WinUI `ComboBox::ArrangePopup`/`GetNonPannablePopupLayout` 实现：弹层位置 = 字段顶 − 6 DIP − 36 DIP × 选中行号，选中行压在字段上。150% DPI 实测（临时 UIA 探针）：Colors 字段顶 551 px，Blue 行顶 552；选 Yellow 后列表顶 381、Yellow 行顶 552；Font 选 Calibri 时字段顶 733、Calibri 行顶 735。Font Size 的 14 项列表：11 行推出索引 2.98、24 行 8.98，48 与 72 被窗口顶边夹住（推出索引同为 9.96）——NSH 把弹层夹在窗口内，WinUI 则滚动列表内容保持选中行对齐，已记入组件文档与下方边界。
- **动效复验**（基线 `7a374b0`，未提交改动）。以生产时长录取 Font 样例的 [展开中间帧](../target/windows-combo-box-specimen/animation-open-frames.png)：按 Calibri 行中心取样，早期帧的上下边界各距中心约 84 物理像素，之后上边先到达弹层边缘，行位置不动。`Esc` 后首张有效采样从约 30 ms 开始，已无弹层像素，后续帧无残留。Rust 几何测试覆盖居中/偏心初始高度、上下等距与滚动视口估算。
- **本轮检查范围**。最终格式、工作区 Clippy、ComboBox 定向单测、独立样张构建及 Windows 原生探针均通过。工作区测试在增加空列表/分组保护前通过，最终复跑等待共享 Cargo 产物锁后取消；工作区 rustdoc 在记录到 Gallery 后无进一步输出，已取消；未完成全量二进制构建。在线 `cargo deny` 无法连接 GitHub，离线复验通过（RustSec 缓存 `7720381`，2026-12-05；未在线复核撤回状态）。
- **截图**。[浅色静止](../target/windows-combo-box-specimen/light.png) · [浅色展开](../target/windows-combo-box-specimen/light-open.png) · [深色展开](../target/windows-combo-box-specimen/dark.png) · [高对比度预览](../target/windows-combo-box-specimen/high-contrast.png) · [减少动效](../target/windows-combo-box-specimen/reduced-motion.png)

#### 展开时长与阴影复验

同一基线 `7a374b0` 加未提交 ComboBox 改动，Windows 150% DPI。按 [WinUI 源码时长](https://github.com/microsoft/microsoft-ui-xaml/blob/main/dxaml/xcp/dxaml/lib/SplitOpenThemeAnimation_Partial.h#L16-L17)保留 250 ms，移除阴影留白对裁剪终点的影响；展开完成帧才应用阴影。Rust 定向测试覆盖居中和偏心选项在 249 ms 仍未到真实边界、250 ms 解除裁剪。

[Font 展开取帧](../target/windows-combo-box-specimen/animation-shadow-frames.png)使用未放慢的独立样张：拍摄区间 26–53 ms、195–218 ms 分别匹配 124/246、245/246 个展开后的列表像素，两个区间都没有采到阴影（0/352）；301–319 ms 列表和阴影采样点全部匹配稳定帧。入场中途按 Esc 无残留，立即重开重新裁剪、无阴影闪现；开启样张的减少动效后直接显示完整弹层和阴影。拍摄区间是 `PrintWindow` 调用的开始与结束，不等同于精确的显示帧时间。

本次格式、工作区 Clippy（`--all-targets -- -D warnings`）、工作区测试、库 Rustdoc、独立 `combo_box` 二进制构建、Git 差异检查与 Windows 独立探针通过。工作区 Rustdoc 在输出 Gallery 后停滞、已取消；未构建或启动 Gallery 二进制。依赖审核使用离线 RustSec 快照 `7720381`（2026-12-05）并通过，未在线核对撤回状态。

#### 阴影淡入复验

展开仍为 250 ms，阴影改为展开后单独淡入 160 ms。[独立样张取帧](../target/windows-combo-box-specimen/animation-shadow-fade-frames.png)在 195–225 ms 仍未采到阴影；325–351 ms 与 365–392 ms 时列表采样点已全部与稳定帧相同，阴影区域相对于稳定帧分别达到 17.9% 与 67.8% 的变暗幅度；470–487 ms 达到完整阴影。淡入中按 Esc 仍立即移除弹层，重开时没有残留阴影；减少动效直接显示完整阴影。独立 Windows 探针四种外观及工作区测试、Clippy 通过，未启动 Gallery。

#### Font Size 多余滚动条复验

Windows 150% DPI，720 × 900 DIP 独立样张。原先十四行已经占满 504 DIP 行视口，上下留白仍被计为可滚动内容；滚轮让首行移位并显示滚动条，[修复前截图](../target/windows-combo-box-specimen/size-scrollbar-wheel-baseline.png)。将留白移到弹层外框上之后，字号列表的首尾行位置不因滚轮移动，选中行仍与字段对齐，[修复后截图](../target/windows-combo-box-specimen/size-after-wheel.png)。新增原生回归断言在旧二进制上失败、在新二进制上通过。长列表仍受相同行视口高度限制，保留 NSH 滚动。[阴影淡入复验](../target/windows-combo-box-specimen/animation-shadow-fade-after-scroll-fix.png)仍能采到展开无阴影、渐入与完整阴影。格式、工作区 Clippy、工作区测试、库 Rustdoc、独立样张构建和探针通过；依赖审核使用同一离线 RustSec 快照。未构建或启动 Gallery 二进制。

#### 2026-12-07 审核问题复验

基于 `81c3bd2`，Windows 150% DPI。[独立样张探针](../scripts/windows/smoke_combo_box_specimen.py)通过浅色、深色、高对比度预览和减少动效四轮。正常高度的字号列表可完整显示十四项，缩短窗口后可滚到 `72`、选中并重开，选中行仍在客户区内。[短窗口截图](../target/windows-combo-box-specimen/size-short-window.png)

真实 `Alt+Down` 可开合列表。高对比度预览中，方向键将高亮移到目标项，像素变化与 Enter 提交结果一致。临时原生样张复验了展开中禁用后立即收起、零次选值回调及原值保留，也核对了分组标题后的选中行对齐、四十项列表的 `Home` / `End` 导航，以及未设初始值时先高亮再确认的行为。选中行滚出虚拟渲染范围后，NSH 会暂时把弹层放回字段一侧。

按生产时长取帧，展开裁剪期间未采到阴影，完全展开后采到由弱到强的阴影；淡入中按 Esc 立即关闭，重开从起始状态播放，启动时启用减少动效则直接落位。另在 NSH Core 向已挂载组件注入减少动效环境变化，确认入场中停止请求动画帧，随后重开也跳过动画，恢复偏好后再次打开会播放入场。桌面选项在指针按下时提交并关闭，组件规范据此修正了旧记录中的选中标记缩放说明。

格式、Git 差异检查、工作区 Clippy、32 项库测试、库 Rustdoc、独立样张构建与 Windows 探针均通过。依赖审核沿用离线 RustSec 快照 `7720381`（2026-12-05）。Gallery 仅做编译检查。

#### 2026-12-07 展开边框复验

基于 `7b6c8f9`，Windows 150% DPI。核对 WinUI `ComboBoxDropdownBorderThickness=1` 与 `BackgroundSizing="InnerBorderEdge"`，将描边改为在默认窗口底色上的合成色。浅色四边从 `#F0F0F0` 改为 `#E5E5E5`，深色从 `#212121` 改为 `#1A1A1A`。四边像素断言在旧二进制上失败，在新二进制的浅色、深色、高对比度预览和减少动效场景均通过。[浅色截图](../target/windows-combo-box-specimen/light-open.png) · [深色截图](../target/windows-combo-box-specimen/dark.png)

格式、Git 差异检查、工作区 Clippy、库测试、库 Rustdoc、离线依赖审核与独立样张构建通过。Gallery 仅做编译检查。

#### 2026-12-07 选项悬停复验

Windows 150% DPI。用真实鼠标在旧二进制复现 Green 底色残留。浅色独立样张的回归探针通过 Windows 鼠标移动消息移入 Green，再移出弹层。修正后 Green 回到普通底色，Blue 保留选中底色，列表保持展开。方向键可以重新显示当前行的高亮，从键盘切回鼠标后，鼠标移出也能清除 Red 的悬停底色。[悬停截图](../target/windows-combo-box-specimen/light-hover.png) · [移出截图](../target/windows-combo-box-specimen/light-hover-leave.png)

Windows 独立样张、高对比度方向键与 Alt+Down、短窗口滚动、格式、Git 差异检查、工作区 Clippy 与库测试通过。

#### 2026-12-07 选中条按压动效复验

Windows 150% DPI。WinUI 的 `SelectedPressed` 用 167 ms 和 `cubic-bezier(0,0,0,1)` 将选中条的高度从 16 DIP 缩到 10 DIP。[官方模板](https://github.com/microsoft/microsoft-ui-xaml/blob/main/controls/dev/ComboBox/ComboBox_themeresources.xaml#L721-L727)

独立样张的蓝色像素从 24 行缩至 14 行（两端的抗锯齿像素未计入），并采到 16 行的中间帧。减少动效轮从初始高度直接落到按压高度。探针也检查拖出行时恢复、在行内松手后收起列表、选值保留以及重开时的初始高度；旧二进制在按住后高度断言失败。[展开](../target/windows-combo-box-specimen/light-open.png) · [按住](../target/windows-combo-box-specimen/light-selected-pressed.png) · [减少动效](../target/windows-combo-box-specimen/reduced-motion-selected-pressed.png)

独立样张构建、格式、Git 差异检查、工作区 Clippy 和 32 项库测试通过。Gallery 仅做编译检查。

### 2026-12-06 RadioButton

#### 问题与结果

被测版本为 `1a2c947` 加本次未提交的修复。对照官方 [RadioButton 模板](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/CommonStyles/RadioButton_themeresources.xaml#L194)、[RadioButtons 组资源](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/RadioButtons/RadioButtons_themeresources.xaml)、[Gallery 示例 XAML](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/RadioButton/RadioButtonPage.xaml#L21-L74)和[颜色处理](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/RadioButton/RadioButtonPage.xaml.cs)。旧版默认选择 Option 1，Gallery 缺少颜色示例，样张又用两个色板；现在两处共用[同一份示例](../examples/shared/radio_button.rs)，初始无选中项，Background / Border 只更新同一块色板的对应属性。

`fluent_radio` 现在返回可直接组成数组的 `RadioOption`（仍可直接作为子元素）；[内置单列／单行组](../src/controls/radio/group_layout.rs)避免竖组响应左右键或方向键首尾循环。自定义 `fluent_radio_group` 和独立选项仍走 NSH 原入口。修复不改变 RadioButton 的绘制状态矩阵，也不改动 CheckBox / ToggleButton 的实现；复验由库测试覆盖。中英文 README、[子系统索引](subsystems/README.md)和 [RadioButton API](controls/radio-button.md)已同步。

#### 验证记录

Windows x64 10.0.26200，NSH 0.7.2，rustc 1.98.0，NSH 原生 Windows 窗口、Segoe UI、150% DPI。

- **通过：原生样张**。`cargo build -p fluent-nsh-showcase --bins --locked`；`python scripts/windows/smoke_radio_button_specimen.py --out target/windows-radio-review`。核对初始提示、同组单一 Tab 停点、Space、纵横组方向键、跳过禁用项、点击与 UIA `Select`、260 DIP 长标签换行。两种禁用用例的 UIA `Select` 都报 `element-not-enabled`，禁用回调计数始终为零。共享预览为 50 DIP 高、10 DIP 边框，两组各三项的色值和互不干扰均通过。
- **通过：样式与动效**。浅色已选内点静止／悬停／按下实测为 14／16／12 px；本轮悬停转按下按帧采到 16 → 14 → 12 px，没有回弹。减少动效首个可采帧已在目标尺寸（悬停约 62 ms、按下约 55 ms；不推断这之前的实际画面）。未选按住的白点只缩放、不淡入。深色核对未选叠层与强调色；高对比度预览核对 Highlight 描边与内点、HighlightText 选中填充。截图：[浅色](../target/windows-radio-review/light.png) · [深色](../target/windows-radio-review/dark.png) · [高对比度预览](../target/windows-radio-review/contrast.png) · [减少动效](../target/windows-radio-review/reduced-motion.png)。
- **通过：静态验证**。`cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test -p fluent-nsh --lib --locked`（39 项）、库 Rustdoc（`cargo doc -p fluent-nsh --no-deps --locked`，`RUSTDOCFLAGS=-D warnings`）和离线 `cargo deny --offline --locked check`。RustSec 数据库为本地缓存 `7720381`（2026-12-05），未在线复核撤回状态；只有重复版本警告。
- **回归失败证据**。用 NSH 原组按修复后的「未选中时进出组」流程运行同一探针，曾在第二个 Tab 失败（仍未离开 Options）；改为每组一个原生焦点停点后通过。探针只在验证按住像素时注入真实按下，且失败也会释放鼠标。
- **未验证**。工程 Gallery 只做编译检查，不构建或启动，不运行其组合桌面探针。未复验系统高对比度、系统动画开关、其他 DPI、中文长标签、窄窗口、macOS、Ctrl 加方向键的原生按键路径。渐变描边近似和多行网格限制见 [RadioButton](controls/radio-button.md#已知偏差)。

### 2026-12-06 ToggleSwitch

基准为工作树分支 `ToggleSwitch` 的 `7a374b0`（合并审核后的 CheckBox）加未提交改动。Windows x64 10.0.26200、150% DPI、NSH 0.7.2、rustc 1.98.0。对照本机 WinUI 3 `generic.xaml`（`microsoft.windowsappsdk.winui/1.8.260224000`，`DefaultToggleSwitchStyle` 26122–26553 行）与 [WinUI Gallery 的 ToggleSwitch 页](https://github.com/microsoft/WinUI-Gallery/blob/main/WinUIGallery/Samples/ToggleSwitch/ToggleSwitchPage.xaml)。新增 [`fluent_toggle_switch` / `fluent_toggle_switch_with_content`](../src/controls/toggle_switch.rs)，文档落在 [ToggleSwitch](controls/toggle-switch.md)，独立样张 `showcase/src/bin/toggle_switch.rs`，探针 `scripts/windows/smoke_toggle_switch_specimen.py`。

- **几何**。无标题开关的 UIA 盒为 231×60 物理像素，即 154×40 DIP（`ToggleSwitchThemeMinWidth`）。轨道从盒左沿起恰好 40×20 DIP，行内上下各留 10 DIP；1 DIP 描边落在盒左沿；12 DIP 圆点距轨道内沿 4 DIP；内容文字距轨道 12 DIP。标题在轨道上方 4 DIP。滑块容器 20 DIP，开态位移 20 DIP。
- **配色**（浅色页 #F3F3F3 上取色）：关态填充 237、悬停 229、按下 220；关态描边 134；关态圆点 90。开态填充 (0, 103, 192)，圆点白。深色关态 29／42／48、描边 154、圆点 204，开态 (76, 194, 255)。高对比度预览下关态为黑底白描边、开态为 Highlight 填充与 HighlightText 圆点，禁用描边与文字为 GrayText。
- **交互**。UI Automation 里两个开关都是唯一的 `Button` 节点并暴露 Toggle 状态（`Off`／`On`）；On/Off 内容文字对 UIA 隐藏。真实指针按下时只进入按下像素、不提交，松开才切换并同步 `IsOn` 与 `Toggle work` 读数；Space 按下不提交、松开提交一次。禁用开关 `enabled == false`，点击与键盘都不改变状态。
- **动效**。按下后连拍：轨道在约 83 ms 内出现严格介于两端的中间色（浅色与深色各采到中间帧），圆点尺寸由 12 变 14（悬停）与 17×14 的胶囊（按下，外缘距轨道边框 3 DIP、另一端贴住滑块内侧边缘，实测 3.3 DIP，按下胶囊实测约 16 × 13.3 DIP）；滑块位移在同一段采样里从 0 走到 20 DIP。`--reduced-motion` 轮首个可见帧即终态，没有任何中间样本。高对比度轮因为截图延迟可能采不到 83 ms 的中段，只断言终态。
- **Gallery 示例的配套指示环**。开关开启时右侧 32 DIP 的强调色圆弧出现并持续旋转（两帧间隔 180 ms 的裁剪区域不同），关闭时消失；减少动效下不旋转。这是 Gallery 里 `ProgressRing IsActive="{x:Bind ToggleSwitch2.IsOn}"` 的本地替身，不是新的 ProgressRing 控件。
- **Gallery 页面**。`gallery/src/gallery_switch.rs` 把 Gallery 的两个 `ControlExample` 搬进工程图库：标题与片段标题一致（"A simple ToggleSwitch." / "A ToggleSwitch with custom header and content."），第一个示例带 Disable 选项与 `simple ToggleSwitch` 可访问名称，第二个示例为 `Toggle work` / `Working` / `Do work` 加指示环，并各带 Copy 源码面板。侧栏条目改名为 `ToggleSwitch`。
- **回归**。`cargo fmt --all --check`、workspace Clippy（`--all-targets -- -D warnings`）、34 项库测试（含 6 项 ToggleSwitch 几何／配色／高对比度测试）、Gallery 库的 8 项测试（含 `gallery_switch::tests::snippets_use_the_public_entries`）、库与 showcase 的测试目标通过；独立 `toggle_switch` 样张的浅色、深色、高对比度预览与减少动效四轮探针全部通过。[浅色](../target/probe/toggle-switch/light.png) · [深色](../target/probe/toggle-switch/dark.png) · [高对比度预览](../target/probe/toggle-switch/contrast.png) · [减少动效](../target/probe/toggle-switch/light-reduced.png)
- **边界**。未构建或启动工程 Gallery（只做 `cargo check`）；未复验真实系统高对比度与系统动画开关、其它 DPI、macOS 与 Linux；滑块滑动时长是对 `RepositionThemeAnimation` 的等价近似（167 ms）；按压圆点是 17×14 的胶囊，外缘固定留 3 DIP、内缘贴住滑块边缘（开态靠右、关态靠左）；点击标题也会切换（整个控件是一个按钮）；未实现 `OnContentTemplate`。拖动切换见下方追加记录。

**按压动效复验（同一基准，追加未提交改动）**。用 [Windows 探针](../scripts/windows/smoke_toggle_switch_specimen.py)对真实指针按下采集桌面合成器的轨道中心行。150% DPI 下，关态圆点的左右边界（相对轨道左缘，物理像素，右端不含）从 `[5,25)` 到先内移的 `[6,28)`，再扩至 `[5,30)`、`[5,31)`；减少动效只采到 `[5,25)` → `[5,31)`。旧二进制只有悬停与胶囊终态，无法满足内移过渡帧断言。新增几何单测直接核对开、关两种方向的起始圆形、中间宽度和 17×14 DIP 终态。最终探针的浅色、深色、高对比度预览、减少动效四轮通过；`cargo fmt --all --check`、workspace Clippy、workspace 测试（库 35 项、Gallery 库 8 项）与全部二进制构建通过。workspace Rustdoc 停滞后终止，`cargo deny --locked check` 无法连到 GitHub 更新 RustSec 公告库，均不计为通过。未复验 macOS 或实际系统高对比度配置。

**拖动复验（同一基准，追加未提交改动）**。对照 [WinUI `MoveCompleted`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/dxaml/lib/ToggleSwitch_Partial.cpp#L442-L475)。[Windows 探针](../scripts/windows/smoke_toggle_switch_specimen.py)在 150% DPI 下，用实际指针按住验收：2 DIP 短拖仍移动且松手不误作点击；越过端点后折返仍正确限位；拖回原点不中途提交；两方向恰到 10 DIP 均在松手时切换；移出控件后松手仍完成；注入失捕获消息后取消；事后 UIA Toggle 保持可用。浅色、深色、高对比度预览及减少动效四轮通过，旧二进制则失败于 `Off: capsule must follow X to 2 DIP`。格式、工作区 Clippy、测试（库 37 项、Gallery 库 8 项）及全部二进制构建通过；工作区 Rustdoc 再次停滞后终止，未重跑前述受网络阻断的依赖审计。未用实物触屏、RTL 或 macOS 复验。

**拖动端点间距复验（同一基准，追加未提交改动）**。旧样张在关态将胶囊拖到右端时，中心行像素断言失败于 `Off: capsule must follow X to 20 DIP`。修正后，几何测试核对两态共用的三个胶囊区间：左端 `[3,20]`、中点 `[11.5,28.5]`、右端 `[20,37]`，单位均为 DIP；松手阈值仍使用原始指针位移。150% DPI 的 [Windows 探针](../scripts/windows/smoke_toggle_switch_specimen.py)在浅色常规与减少动效下验证双向端点、反向拖动和松手；完整四轮探针通过。工作区格式、Clippy、测试（库 38 项、Gallery 库 8 项）及样张构建通过。

**控件审核修复复验（`a8a08a4` 加未提交改动）**。只验证 ToggleSwitch 本体与独立样张；自有 Gallery 及其专用探针本轮不改。Windows 11 x64 26200、150% DPI、NSH 0.7.2。构建 `cargo build -p fluent-nsh-showcase --bin toggle_switch --locked` 后，运行 [独立探针](../scripts/windows/smoke_toggle_switch_specimen.py)，浅色、深色、高对比度预览及减少动效四轮通过：开启后禁用仍暴露 UIA `On` 且不可用；轨道中心浅色为 191、深色为 67，高对比度为窗口底色并保留 `GrayText` 描边。增加 `--touch` 的独立验收通过：从开关起手注入原生纵向触摸可滚动父容器，开关状态不变；横向拖动仍在松手后提交。滑动检查按帧测量圆点边缘，浅色轮约 38 ms 实测边界 `23..40 px`，介于端点 `7..23 px` 与 `37..53 px`；31 组仅轨道淡入且圆点瞬移的合成帧均无法通过位移断言。未在 Windows 实物触屏或 macOS 复验；本轮未重跑之前受阻的 Rustdoc 与在线依赖审计。

### 2026-12-07 Slider

#### 问题与结果

被测版本为 `bb9f33f` 加本次未提交的改动。对照官方 [Slider 主题资源](https://github.com/microsoft/microsoft-ui-xaml/blob/main/controls/dev/CommonStyles/Slider_themeresources.xaml)、[`Slider_Partial.cpp` 的取值与拖动换算](https://github.com/microsoft/microsoft-ui-xaml/blob/main/dxaml/xcp/dxaml/lib/Slider_Partial.cpp)、[Gallery Slider 页](https://github.com/microsoft/WinUI-Gallery/tree/main/WinUIGallery/Samples/Slider)与[颜色令牌](https://github.com/microsoft/microsoft-ui-xaml/blob/main/controls/dev/CommonStyles/Common_themeresources_any.xaml)。此前库内没有 Slider；NSH 自带的滑块无法承载 WinUI 的模板（滑块是单个元素，放不下随指针态缩放的 12 DIP 内点；滑块中心走满整条轨道，而 WinUI 是 `fraction × (轨长 − 18)`，两端滑块完整落在轨内），因此新增[自绘实现](../src/controls/slider.rs)，公开 [`fluent_slider` / `fluent_slider_with_commit`](../src/controls/slider.rs) 与 `SliderSettings`，文档落在 [Slider](controls/slider.md)，独立样张 `showcase/src/bin/slider.rs`，探针 `scripts/windows/smoke_slider_specimen.py`。

#### 验证记录

Windows x64 10.0.26200，NSH 0.7.2，rustc 1.98.0，NSH 原生 Windows 窗口、Segoe UI、150% DPI。

- **通过：原生样张**。`cargo build -p fluent-nsh-showcase --bins --locked`；`python scripts/windows/smoke_slider_specimen.py`，浅色、深色与高对比度预览三轮全部通过（`slider specimen: ok`），产物在 `target/probe/slider/`。UIA 中九个滑块都是唯一的 `ControlType.Slider`，`enabled` 与设置一致（`Slider5` 为 false，其余 true），都没有可命名的子节点。
- **几何**。200 DIP 宽的滑块 UIA 盒为 300×48 物理像素，即 200×32 DIP（`SliderHorizontalHeight`）；290 DIP 宽为 435×48；120 DIP 宽为 180×48；早期垂直样张用 32×150 DIP；最终 Gallery 对照样例为 100×100 DIP，32 DIP 是内部轨道带宽，不是样例宽度。滑块中心行程等于轨长 − 18：在 25% 与 75% 处点击分别落到 25 与 75，两端点击落到 0 与 100；18 DIP 滑块盒不出轨道，22 DIP 圆盘允许 2 DIP 外伸（`Border Margin="-2"`）。
- **配色**（浅色页 #F3F3F3 上取色）：轨道 134（`ControlStrongFillColorDefault` 的 `#72000000` 合成值）、禁用轨道 166（`#51000000`）、强调填充 (0, 103, 192)（`AccentFillColorDefault`）、滑块圆盘白、1 DIP 描边 15% 黑、内点强调色。深色轨道 154（`#8BFFFFFF`）、禁用 87（`#3FFFFFFF`）、强调填充 (76, 194, 255)、圆盘 69（`ControlSolidFillColorDefault` 的 `#454545`）。高对比度预览下轨道与刻度为窗口白、强调填充为 Highlight 黄，圆盘为 ButtonFace 黑并配窗口文字色描边，内点为黄，禁用轨道为 GrayText。
- **交互**。按轨道任意位置直接跳值并立即回调一次 `Change`；按住滑块拖动时每步回调 `Change`、松手回调一次 `ChangeEnd`（样张读数 `Slider1 value=… changes=… commits=…` 中 changes 远多于 commits）；`Slider2`（500～1000、步长 10）在 0%、1/3、100% 处分别读到 500、670、1000，最大值可达；`Slider3`（每 20 一格、`SnapsTo=StepValues`）在 50% 处落到 50；垂直 `Slider4`（−50～50）在底部、中部、顶部依次读到 −50、0、50，即最小值在底部。禁用滑块点击后保持 40。键盘焦点停在滑块上后，Right → 26、Left → 25（步长 1）、PageUp → 35（范围十分之一）、Home → 0、End → 100，UIA `focused` 同时成立。
- **刻度与指针态**。外侧刻度上下两排、每 20 一格，`TickPlacement` 为 TopLeft 时只有上排（下排为画布色）、BottomRight 时只有下排、Inline 时刻度落在轨道行并使用 `ControlFillColorInputActive` 的浅色白、None 时两侧都没有刻度。悬停时内点由 12 DIP 放大到 14 DIP（测得直径 14），离开后回到 12。
- **数值气泡**。对照 `SetDefaultThumbToolTip`、`DefaultDisambiguationUIConverter` 与 `UpdateThumbToolTipVisibility`：按住水平滑块时，滑块正上方 20 DIP（`DEFAULT_MOUSE_OFFSET`）出现白底圆角气泡并显示当前值，拖动到新值后气泡跟随滑块并换成 `75`，松手后淡出消失；垂直探针当时只在行程中点检查左侧 20 DIP 处的数字，未检测到中点两侧的位置反向；修复后的复验见下文。键盘调整后同样显示，焦点移到下一个滑块时收起。气泡按 `StepFrequency` 的小数位格式化，样式取 `ControlSolidFillColorDefault` + `ControlElevationBorderBrush` 与 15 DIP 文本，阴影按 `ElevationHelper.cpp` 的 `s_elevationBaseDepth` = 32 交给 `theme_shadow`（Y 9 / 模糊 12 / 扩散 −2 / 14% 黑）；键盘调整后气泡与滑块的距离改为 12 DIP（`DEFAULT_KEYBOARD_OFFSET`）。截图：[水平气泡](../target/probe/slider/tooltip.png) · [拖动中](../target/probe/slider/tooltip-drag.png) · [垂直气泡](../target/probe/slider/tooltip-vertical.png)。
- **Gallery 示例的对照**。按用户要求展示 WinUI Gallery 的四例，本轮放在[独立样张](../showcase/src/bin/slider.rs)里而不是工程 Gallery：样张复刻 “A simple Slider.”、“A Slider with a range and steps.”、“A Slider with tick marks.”（带 Snaps to: StepValues／Ticks 单选）与 “A vertical Slider.”，每例下方是 Gallery 式的 `Output SliderN.Value = …`；宽度 200／200／290／100 DIP 按 Gallery 声明，通过外层定宽容器实现（组件本身横向填满父容器，等价 WinUI 的 `HorizontalAlignment="Stretch"`）。截图：[四个示例](../target/probe/slider/light.png) · [刻度与垂直示例](../target/probe/slider/light-bottom.png)。
- **静态验证**。`cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`（零警告）、`cargo test --workspace --locked`（库 68 项、Gallery 库 8 项）、`RUSTDOCFLAGS=-D warnings cargo doc -p fluent-nsh --no-deps --locked` 与 `cargo build --workspace --bins --locked` 通过。workspace 版 `cargo doc` 本轮在本机会停在 `fluent-nsh-showcase` 的 rustdoc（无子进程输出、超过十分钟），库 crate 的文档在 `-D warnings` 下是干净的。本轮未重跑离线依赖审核。
- **未验证与已知偏差**。数值气泡画在控件内部而非 WinUI 的独立 `ToolTip` 弹窗，靠近窗口边缘时可能被裁剪，也不进无障碍树（数值仍由 `Adjustable` 的 value 暴露）；未实现 `IsDirectionReversed` 与对数刻度；垂直滑块的轨道在容器内水平居中，而 WinUI 模板是固定列 `14 / Auto / 14` 靠左；未用实物触屏、RTL、macOS 或真实系统高对比度复验；工程 Gallery 本轮未接入 Slider 页面，展示与回归都以独立样张为准。

**审核修复复验（`8b8d0fa` 加未提交改动）**。Windows 11 x64 26200、NSH 0.7.2、150% DPI。重新构建独立样张 `cargo build -p fluent-nsh-showcase --bin slider --locked`，运行 [原生探针](../scripts/windows/smoke_slider_specimen.py) `--out target/probe/slider-fix`，浅色、深色、高对比度预览与独立生命周期用例均通过。前三轮分别从轨道本身取样，而非从同色圆点取样，并检查外侧刻度的端点与滑块中心行程对齐。浅色轮实时修改四个数值选项并反转端点，核对指针使用 `StepFrequency`、键盘使用独立步进、`Ticks` 模式按刻度前进；松手没有末次 Move 或末次 Move 坐标过期时，最终值仍来自释放位置。回归覆盖拖动中禁用后无后续变更或提交、提交回调卸载后进程无 panic。垂直气泡分别在 −30 和 30 取样，验证与滑块同向移动。[独立样张](../target/probe/slider-fix/light.png) · [垂直气泡 −30](../target/probe/slider-fix/tooltip-vertical.png) · [垂直气泡 30](../target/probe/slider-fix/tooltip-vertical-drag.png)。

`cargo fmt --all --check`、`cargo test -p fluent-nsh --lib --locked`（71 通过，其中 Slider 13 项）及 `cargo clippy -p fluent-nsh -p fluent-nsh-showcase --all-targets --locked -- -D warnings` 通过。未构建或运行工程 Gallery；未运行独立的减少动效或其它 DPI 探针。此处的四轮是三种外观加生命周期，不是四种外观。

### 2026-12-07 AutoSuggestBox

基准 `0f6f71b` 加未提交改动，Windows x64 10.0.26200、150% DPI、NSH 0.7.2、rustc 1.98.0。对照 [WinUI AutoSuggestBox 主题](https://github.com/microsoft/microsoft-ui-xaml/blob/main/controls/dev/AutoSuggestBox/AutoSuggestBox_themeresources.xaml) 与 [WinUI Gallery 的 AutoSuggestBox 页](https://github.com/microsoft/WinUI-Gallery/blob/main/WinUIGallery/Samples/AutoSuggestBox/AutoSuggestBoxPage.xaml)。新增 [`fluent_auto_suggest_box`](../src/controls/auto_suggest_box.rs)，文档落在 [AutoSuggestBox](controls/auto-suggest-box.md)，独立样张 `showcase/src/bin/auto_suggest_box.rs`（720 × 900），探针 [smoke_auto_suggest_box_specimen.py](../scripts/windows/smoke_auto_suggest_box_specimen.py)。

- **几何**。字段为 300 × 32 DIP（`TextControlThemeMinHeight`），圆角 4 DIP，默认四边 1 DIP 描边、底边取深色；聚焦时底边改为 2 DIP 强调色，其余三边与圆角不变，不画外圈。左右内缩 10 DIP；右侧查询与清除按钮各占 32 DIP 列，查询按钮 32 × 28、距右 4 DIP。弹层与字段同宽、紧贴字段下方（0 DIP），打开时字段底角与弹层顶角切平形成连体，底部圆角 8 DIP、1 DIP 描边、纵向内边距 2 DIP，列表最大高 374 DIP；行为 32 DIP（带说明 44 DIP），左右内边距 12 DIP，选中条 3 × 16 DIP。
- **交互**。UIA 里两个输入框是 `ControlType.Edit`，名称取无障碍标签（`Type a cat breed` / `Type a control name`）；查询按钮名称 `Submit query`，有文字时出现 `Clear text`。在基础框输入 `bri`，弹层出现 `British Longhair`、`British Shorthair` 两个 `ControlType.MenuItem`；按 Down 后字段写入 `British Longhair`、该行显示强调色选中条，右侧输出文字同步；按 Enter 关闭弹层并保留该值。搜索框输入 `butt` 只剩 `Button`，按 Esc 关闭弹层且文本保留，再按 Enter 提交查询，详情面板显示 `Button` 与 `A control that responds to user input.`；独立一轮里输入 `chec` 后调用查询按钮的 UIA `Invoke`，同样提交并显示 `CheckBox` 详情。
- **键盘**。原生单行编辑框会吞掉 Up/Down 用于移动插入符，因此导航通过窗口级 `on_key_with("down"/"up")` 绑定实现（与 NSH ComboBox 相同做法），只在控件聚焦或弹层打开时注册；`Enter`/`Escape` 仍由输入框的按键回调处理。Down 首次选中第一项，Up 从末尾回绕；禁用的“No results found”行不参与高亮和选择。
- **颜色**。浅色默认字段用 `ControlFillColorDefault`（`control_fill`），顶／左右 `ControlStrokeColorDefault`（`CONTROL_EDGE`），底边 `ControlStrongStrokeColorDefault`（`CONTROL_EDGE_STRONG`）；聚焦填充改为 `surface`，仅底边换成 `focus` 的 2 DIP 下划线，三边保持默认色。弹层 `AutoSuggestBoxSuggestionsListBackground`（此处用 `surface` 近似 Acrylic）与 `AutoSuggestBoxSuggestionsListBorderBrush`；行悬停/高亮 `SubtleFillColorSecondary`，选中条取强调色；说明文字 `TextFillColorSecondary`。深色与高对比度走同一 `Palette`，但本轮未做像素对照。
- **样式修正（2026-12-07 追加）**。初版把聚焦画成四边强调色加外圈焦点环，和 WinUI 不符。核对本机 `Microsoft.WindowsAppSDK.WinUI 1.8.260224000` 的 `Themes/generic.xaml`：`TextControlBorderThemeThickness=1`、`TextControlBorderThemeThicknessFocused=1,1,1,2`（高对比度 `2`）、`TextControlThemePadding=10,5,6,6`，聚焦只抬高底边并把描边换成 `TextControlBorderBrushFocused`，没有外圈。已改为默认四边 1 DIP（底边 `CONTROL_EDGE_STRONG`）、聚焦底边 2 DIP `focus`，删除焦点环，左内缩改为 10 DIP。
- **连体修正（2026-12-07 追加）**。WinUI 的 `DefaultAutoSuggestBoxStyle` 给控件设 `primitives:AutoSuggestBoxHelper.KeepInteriorCornersSquare="true"`；`AutoSuggestBox_Partial.cpp` 的 `UpdateSuggestionListPosition` 把 `Popup` 对齐到 TextBox 的 `ContentElement` 底边，列表因此紧贴字段、没有间距。已把弹层锚点从输入框内容改为字段外框、偏移 4 DIP 改为 0，并在打开时把字段底角与列表顶角切成直角；关闭后恢复 4/8 DIP。更新后的 [展开截图](../target/probe/auto-suggest/basic-open.png) 中字段下划线直接接列表，不再有 4 DIP 空隙。
- **滚动跟随（2026-12-07 追加）**。连续按 Down 越过可视区域后，旧实现只移动高亮、不滚动列表。现在每行持有 `ElementRef`，导航时调用 `reveal(RevealOptions::vertical(Nearest))`，当前项保持可见；使用 `Nearest` 而不是 `start`，避免每次按键都把列表跳回顶部。输入 `e` 产生 24 条建议后连按 15 次 Down，`Cornish Rex` 高亮停在列表底边且可见（[截图](../target/probe/auto-suggest/scrolled.png)）。
- **选中条动画（2026-12-07 追加）**。WinUI 的左选中条由 `ListViewItemPresenter` 在合成层做 grow/shrink，`Themes/generic.xaml` 只给出 `ListViewItemSelectionIndicatorCornerRadius=1.5` 与 `AccentFillColorDefaultBrush`，时长/缓动不公开。本实现让选中条常驻并以 `scale` 0/1 切换，配 `transition_transform().duration(167ms).ease_bezier(0,0,0,1)`（`ControlFastAnimationDuration` + `ControlFastOutSlowInKeySpline`）；旧条缩回、新条长出，按住 Down/Up 时每一步都会看到收缩。减少动效时时长为 0。按下后 40 ms 的截图（[mid.png](../target/probe/auto-suggest-anim/mid.png)）里选中条约为半高，400 ms 后恢复 16 DIP。
- **按住行的收缩（2026-12-07 追加）**。对齐 ComboBox 的按压参数：`ComboBoxItemPillMinScale=0.625`、`ComboBoxItemScaleAnimationDuration=167ms`，只做 `scale_y`，宽度仍为 3 DIP。行的 `on_press_down` 把 `pressed_row` 置为该行文本，已高亮行的 Pill 在 167 ms 内缩到 0.625（16 DIP → 10 DIP）；`on_press_up` 清空，弹层随选择关闭。探针按在已高亮的 “British Longhair” 行上 360 ms 时，Pill 的蓝色像素高度为 13 px，未按时为 21 px（两者比值 0.62）。临时脚本 `target/probe/auto-suggest/presshold.py`。
- **通过：Windows 探针**。`cargo build -p fluent-nsh-showcase --bin auto_suggest_box --locked` 后运行 `python scripts/windows/smoke_auto_suggest_box_specimen.py --out target/probe/auto-suggest`，两轮分别断言基础过滤/Down/Enter/Esc 与查询按钮提交，并保存 `light.png`、`focused.png`、`basic-open.png`、`basic-active.png`、`basic-chosen.png`、`search-details.png`、`query-button.png`；两轮 stderr 均为空。
- **通过：静态验证**。`cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test -p fluent-nsh --lib --locked`（60 项）、`cargo test --workspace --locked`、`cargo build --workspace --bins --locked` 与 `cargo doc --workspace --no-deps --locked`。工作区 Rustdoc 与二进制构建在键盘改动前通过，键盘改动后复跑格式、Clippy 与库测试。
- **未验证 / 边界**。工程 Gallery 未启动；未复验深色、高对比度、减少动效、其它 DPI、实物触屏与 macOS。弹层为固定宽度并跟随字段，不按窗口剩余空间收缩；未实现 Alt+Down、Home/End/PageUp/PageDown、`MaxSuggestions` 等 WinUI 属性；筛选与“无结果”行由调用方提供；输入法组合期间的按键行为未单独验收。

#### AutoSuggestBox 审核修复

基准 `c272720` 加工作区未提交改动，Windows x64 10.0.26200、150% DPI、NSH 0.7.2、rustc 1.98.0。基准在输入 `butt` 后点击 `Button` 只回写文本，焦点切到第二个字段后第一个列表仍留在屏幕上。

- 通过扩展后的 [Windows 探针](../scripts/windows/smoke_auto_suggest_box_specimen.py)，四组均完成且 stderr 为空。用 `cargo build -p fluent-nsh-showcase --bin auto_suggest_box --locked` 构建，再运行 `python scripts/windows/smoke_auto_suggest_box_specimen.py --out target/probe/auto-suggest-fixed`。
- 点击 `Button` 后回写文本、收起列表并显示详情（[点击截图](../target/probe/auto-suggest-fixed/search-click.png)）。用 UI Automation 把焦点从基础框移到搜索框后，旧列表收起，Down 保留基础框的 `bri`。
- 用样张的 `--verify-suggestion-updates` 模式在焦点保持期间修改建议。`Alpha` 重排后仍以 `chosen` 提交，移除后则以当前文字提交。同名 `Beta` 能随数据更新说明、图标和启用状态（[更新截图](../target/probe/auto-suggest-fixed/suggestion-updated.png)）。禁用控件时列表收起，输入框和查询按钮均暴露禁用状态。
- Windows 原生输入框先收到失焦，再派发建议行的按下事件。修复后保留进行中的按压，松手才提交。复测已高亮行的选中条，蓝色像素高度由 21 px 缩到 15 px（约 60 ms）和 13 px（约 360 ms），松开后列表关闭。连续按 15 次 Down 后，列表滚动并保持 `Cornish Rex` 高亮可见（[滚动截图](../target/probe/auto-suggest-fixed/scroll-follow.png)）。
- `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked` 和 `cargo build --workspace --bins --locked` 通过。工作区 Rustdoc 未通过。本机 Cargo 的文档命令卡住，改用 Rust 1.98.0 工具链和独立目标目录后，Rustdoc 报 `E0514`，无法读取依赖元数据。
- `cargo deny --locked check` 的 bans、licenses 和 sources 通过。advisories 因基准锁定的 `serde_json 1.0.154` 未通过，见 [RUSTSEC-2026-0649](https://rustsec.org/advisories/RUSTSEC-2026-0649) 和 [RUSTSEC-2026-0650](https://rustsec.org/advisories/RUSTSEC-2026-0650)。

#### AutoSuggestBox 内嵌按钮的悬停留白

基准 `c272720` 加此前的审核修复，Windows x64 10.0.26200、150% DPI、浅色主题。基准通过新探针复现清空按钮的悬停底色伸出预期内沿。WinUI 在清空按钮的 `ButtonLayoutGrid` 上用 `AutoSuggestBoxDeleteButtonMargin=0,4`，在查询按钮的 `ContentPresenter` 上用 `AutoSuggestBoxInnerButtonMargin=1,3`。本实现将悬停和按压底色画在相应的内层圆角区域。参见 [WinUI AutoSuggestBox 模板](https://github.com/microsoft/microsoft-ui-xaml/blob/main/controls/dev/AutoSuggestBox/AutoSuggestBox_themeresources.xaml)。

- 同一 [Windows 探针](../scripts/windows/smoke_auto_suggest_box_specimen.py) 使用 `--out target/probe/auto-suggest-hover` 通过。探针对照悬停前后的截图，确认两种输入框的清空按钮与搜索框的查询按钮均有四边留白，并复验清空点击和查询提交。[基础清空按钮](../target/probe/auto-suggest-hover/clear-hover.png)、[搜索清空按钮](../target/probe/auto-suggest-hover/search-clear-hover.png)、[查询按钮](../target/probe/auto-suggest-hover/query-hover.png)。
- 工作区格式、Clippy、测试和二进制构建通过。Rustdoc 此次仍超时。依赖审计仍报上述基准告警。

<a id="B2"></a>

## 2026-12-19 · B2 轮播与弹窗的标准按钮、重开和回焦

基准 `3fa30f5bd0b85eee8c04bb7f4b3b660c30f0eed9` 加本地工作树变更，Windows 11 x64 26300、150% DPI、默认字体、NSH 0.9.0 Windows 渲染器、rustc 1.98.0、Python 3.14.7。公开签名不变。改动限于 [Carousel](../src/carousel.rs)、[Dialog](../src/dialog.rs) 的四个按钮及打开焦点，移除根模块私有按钮；不改导航标题栏、建议框辅助按钮或菜单。按钮状态与几何见 [Button](controls/button.md)。

`cargo build --locked --offline -p fluent-nsh-showcase --bin carousel --bin dialog` 后，在仓库根目录依次运行以下探针。每条分别使用默认浅色、`--dark`、`--high-contrast-preview`、`--reduced-motion`，将 `<mode>` 换成对应目录名。保留各样张的产物路径与摘要、UIA JSON、截图和进程日志。

```text
python scripts/windows/smoke_carousel_specimen.py --exe target/debug/carousel.exe --out target/b2/release/carousel/<mode>
python scripts/windows/smoke_dialog_specimen.py --exe target/debug/dialog.exe --out target/b2/release/dialog/<mode>
```

| 项目 | 结果与边界 |
| --- | --- |
| [轮播探针](../scripts/windows/smoke_carousel_specimen.py) | 4 种页数 × 4 模式通过。0、1 页无按钮和计数；2、3 页核对方向键首尾循环、点击、UIA Invoke、Enter 和 Space 每次切一页、焦点与预览隔离。浅色检查轨道像素、回绕和中途反向；减少动效检查直接跳转。组获得焦点仍可能报告 `IsKeyboardFocusable=false`。 |
| [弹窗探针](../scripts/windows/smoke_dialog_specimen.py) | 7 个场景 × 4 模式通过。Cancel 初焦、Tab 循环、Escape、取消、遮罩、UIA 确认、双击只提交一次、Enter 确认；调用方隐藏背景语义，点遮罩不触发背景操作。浅色完整动效截取主按钮退出灰态 `dialog/light/standard/exit.png`。 |
| 重开反例 | 在确认关闭后的下一次 `after_answer` 重开，旧实现未重新挂载，10 次 UIA 采样焦点均留在 Publish。改为每次打开都请求 Cancel 初焦后，`--case reopen` 通过，最终退出只触发一次回焦通知。 |
| 回焦与改焦 | `on_focus_return` 表示已尝试，不是成功信号。分别检查通知计数、触发器 `on_focus_in` 和 UIA 最终焦点。正常关闭回到触发器；隐藏、禁用、卸载均为 1 次请求、0 次返回。在 `on_confirm` 内请求 Edit draft，最终仍回触发器；改在回焦通知内请求则最终到 Edit draft，期间触发器可能短暂获焦。 |
| 视觉 | 从 14 DIP 半粗体改为标准 14 DIP 常规字重，键盘焦点改用外环。150% 下按钮高仍为 48 px；Previous / Next 宽 122 / 86 → 116 / 80 px，Cancel / Publish 宽 102 / 109 → 97 / 103 px。轮播和弹窗间距仍为 12、8 DIP。工作树对照图 `target/b2/buttons-matched.png`。 |

运行记录：旧探针只等焦点就读状态，曾读到上一帧的状态；现在一次轮询同时核对关闭通知和实际焦点。并行构建期间一次高对比度预览在首个 UIA `tree` 超时；隔离复验中还遇到一次重开前的第三次 Tab 等待超时，具体原因未确定。标准场景保留完整 Tab 循环，特殊场景在首次聚焦 Publish 后直接确认，失败时保存最近的控件树。双页反向前曾漏采中间帧，现按原尺寸连续取帧，保留双卡同屏断言及 2 秒上限。

最终串行复验工作树 44 个窗口通过。另导出本批暂存代码，独立构建两样张并用暂存探针复验浅色 11 个窗口通过。最终日志在 `target/b2/release-*.log`，产物元数据和截图在 `target/b2/release/<组件>/<模式>/`，其中 `isolated` 为隔离复验。上述失败日志分别为 `target/b2/dialog-high-contrast-preview.log`、`target/b2/selected-dialog.log`、`target/b2/checkpoint-carousel.log`。

工作树 `cargo fmt --all --check`、全目标 Clippy `-D warnings`、工作区测试（77 项库、1 项样张、1 项文档）、二进制构建、隔离目录 Rustdoc 断链检查和 9 项 Python 会话测试通过。`cargo deny --offline --locked check` 通过；本地公告库 `9af89d8`（2026-12-11），重复依赖、未命中例外和 `pin-project-lite`、`serde`、`serde_core`、`serde_derive` 撤回警告仍在，未联网复核。本批未验证 macOS、其他 DPI、真实系统高对比度切换或讲述人语音。

<a id="combo-popup-bounds"></a>

## 2026-12-19 · ComboBox 展开后闪动

基准 `92ebadd` 加当前未提交工作树，Windows 11 x64 26300、150% DPI、默认字体、NSH 0.9.0 Windows 渲染器、rustc 1.98.0、Python 3.14.7。使用独立样张，未构建或运行 Gallery。报告没有指定主题和缩放。

- **复现**：在 Blue 已选中时点击 Colors 展开。在一次桌面连拍中，275 ms 正常，294 ms 菜单向左、向上各错位 37 px，311 ms 恢复。时间为点击后的采样起点，不是精确呈现时间。旧程序在[新增检查](../scripts/windows/smoke_combo_box_specimen.py)中报 `Popup jumped during reveal`：同一 HWND 的屏幕矩形由 `(45, 290, 385, 561)` 变为 `(8, 253, 422, 599)`。最终行坐标正确，只检查静止画面无法发现这次跳动。
- **原因与修复**：[展开裁剪](../src/controls/combo_box.rs)阶段原本不设阴影，淡入时 NSH Windows 才把阴影算入绘制范围，导致重新定位和扩容。现从首帧使用[最终阴影几何](../src/theme.rs)，Windows 的 32 DIP 深度阴影保留最小非零 alpha，避免量化成零。高对比度仍无阴影。AutoSuggestBox、共享菜单与 Slider 提示使用固定阴影，不经过这次零透明度交接。公开 API、示例入口、动画时长未变，两个 README 无需修改。
- **复验**：`cargo build --locked -p fluent-nsh-showcase --bin combo_box`，`python scripts/windows/smoke_combo_box_specimen.py --out target/combo-flash/verified`。7 个窗口通过，含浅色弹窗边界与阴影出现、深色、高对比度预览、减少动效、短窗口滚动和受控边界。浅色 Colors 从首次可见即为 `(8, 253, 422, 599)`。另对浅色和深色的 Colors、Font、Font Size 分别点击与按 Down 各两次，每次采样 630 ms，24 次均未见边界变化。工作区证据：`target/combo-flash/comparison.png`、`target/combo-flash/repeat.log`、`target/combo-flash/verified/`。未验证 macOS、其他 DPI 或系统高对比度切换。
- **工作区检查**：格式、全目标 Clippy `-D warnings`、测试（库 78、样张 1、文档 1）、二进制构建通过。定制 Cargo 的文档任务无进展且忽略 `--target-dir`，已停止；单换 Cargo 遇到依赖元数据不兼容 `E0514`。统一使用 rustup 的 1.98.0 Cargo、rustc、rustdoc，在独立目录运行 `cargo doc --offline --locked --workspace --no-deps --target-dir target/combo-flash/official` 并拒绝断链，通过。离线 `cargo deny` 通过，公告库 `9af89d8`（2026-12-11），重复依赖、未命中例外和上述撤回警告仍在，未联网复核。日志位于 `target/combo-flash/`。

<a id="C1a"></a>

## 2026-12-20 · C1a 控件内部共享规则

基准 `1aacb79` 加既有工作树和本次未提交的控件、探针、文档差异。Windows 11 x64 26300、150% DPI、Segoe UI、NSH 0.9.0 Windows 渲染器、rustc 1.98.0、Python 3.14.7。测试对象为 `target/debug/` 的独立 Showcase，未构建或运行 Gallery。以下日志路径相对 `target/c1a/`。

- **兼容性**：[焦点和按键辅助函数](../src/controls/interaction.rs)与工作树拆分前的三个函数体逐字一致。Toggle 保留焦点作用域快捷键，链接与分裂按钮保留按键捕获、失焦取消和松键提交。两种列表改从[同一私有模块](../src/controls/selection_pill.rs)取值，不合并选中、高亮或关闭逻辑。对比前后 Rustdoc 的 `controls` 下 41 项声明（含 29 个函数）一致；重导出、资源路径和调用方不变，无需改中英文 README。
- **回归对照**：两项新单测通过。在隔离副本中把焦点环偏移从 2 改成 1 DIP，并移除带 Shift 的捕获组合，两项测试均按预期失败（`focused.log`、`mutation.log`）。
- **首次桌面检查**：13 组中 4 组失败（`windows.log`）。用拆分前源码构建对照样张，前后都复现了三项探针问题（`evidence.log`）：链接取色未声明 `GetPixel` 的指针宽度，改用 `HDC` 并拒绝无效像素；分裂按钮禁用时 Expand/Collapse 返回 `ElementNotEnabledException`（`0x80040200`），现在按异常类型标记，空错误不再算通过；复选框高对比度混合横线的中行是黄色，上一行是黑色，改采中行，未放宽色差。单选组松手后偶发未选中 Option 2，对照时两版均未再现；现在移开指针前等到 UIA 确认选中，移开后复查，保留按住不提交断言。
- **工程检查**：按[工作区矩阵](code-standards.md#验证矩阵)执行格式、全目标 Clippy、工作区测试（库 80、样张 1、文档 1）、二进制构建和依赖审计，另跑全目标 `cargo check`。均通过。Cargo 使用锁文件与离线模式；Rustdoc 用 rustup 同版工具、独立目录 `target/c1a/rustdoc` 和 `-D rustdoc::broken_intra_doc_links` 通过。离线公告库 `9af89d8`（2026-12-11），仍有重复依赖、未命中例外与 `pin-project-lite`、`serde`、`serde_core`、`serde_derive` 撤回警告，未联网复核。
- **最终复验**：`python -m unittest discover -s scripts/windows -p 'test_*.py'` 9 项通过。串行运行 `python scripts/windows/smoke_<名称>.py --out target/c1a/final/<名称>`，名称和退出码见 `final/windows.log`。Button、RepeatButton、ToggleButton、ToggleSwitch、Hyperlink、DropDownButton、SplitButton、ToggleSplitButton、CheckBox、RadioButton、Slider、ComboBox、AutoSuggestBox 共 13 组全部通过。按各探针覆盖浅色、深色、高对比度预览及减少动效，并非每组都跑了四种模式。
- **补充抽查**：单选组同窗连续 5 次从 Option 1 按住再松开 Option 2，移开指针前后均选中 Option 2（`release.log`）。浅色建议框输入 `bri`，按 Down 高亮 British Longhair，再按住该行；按 150% 缩放采样指示条中心列，连续四次稳定的强调色像素由 24 行缩到 14 行，中心保持在行内 25 px，符合 16 → 10 DIP 的目标（允许 1.5 px 光栅误差），松手后列表关闭并保留文字（`pill-stable.log`）。ComboBox 的常规探针另验拖出恢复、重新展开和弹窗边界。
- **边界**：未测 macOS、其他 DPI、真实系统高对比度切换、触屏、IME 或讲述人语音。未迁移控件入口或菜单状态；私有模块及其导入可与探针修正分开撤回。

<a id="C1b"></a>

## 2026-12-20 · C1b 链接、行内开关、复选框和单选组

基准 `5c890f7`。Windows 11 x64 26300、150% DPI、Segoe UI、NSH 0.9.0 Windows 渲染器、rustc 1.98.0、Python 3.14.7。工作树含此前未提交的独立样张、探针及其他组件改动，另导出仅含本次源码的暂存副本验证。日志路径相对 `target/c1b/`。未构建或启动 Gallery。

- **调用方**：[原入口](../src/controls.rs)重导出八个函数和 `RadioOption`，`CheckboxState` 沿用原路径。对照 C1a 和 C1b 的 Rustdoc，`controls` 下 41 项公开声明（含 29 个函数）完全相同。对工作树和暂存副本分别核对迁移前后函数体，除内部路径和可见性外一致。无资源路径或宏迁移；公开用法未变，无需修改双语 README。
- **单选组**：[内置布局](../src/controls/radio/group_layout.rs)连同方向键测试移入[单选模块](../src/controls/radio.rs)，选项字段保持私有。自定义组仍走 NSH；新增 `no_run` 示例从旧路径导入并将两个 `RadioOption` 作为子元素。隔离副本移除 `RadioOption` 重导出后，`cargo test -p fluent-nsh --doc fluent_radio_group` 如期以 `E0432` 失败（`mutation.log`）。该示例验证编译，不证明自定义组在桌面的漫游行为。
- **工程检查**：按[工作区矩阵](code-standards.md#验证矩阵)执行格式、Clippy、测试（库 80、样张 1、文档 2）、构建、文档和依赖审计，另跑全目标 `cargo check`，均通过。使用锁文件和离线模式，Rustdoc 用 rustup 同版工具、`-D rustdoc::broken_intra_doc_links` 和 `--target-dir target/c1b/rustdoc`。离线公告库 `9af89d8`（2026-12-11），重复依赖、未命中例外及 `pin-project-lite`、`serde`、`serde_core`、`serde_derive` 撤回警告仍在，未联网核对。暂存副本限定 `-p fluent-nsh -p fluent-nsh-showcase`，格式、全目标 Clippy 和测试（库 76、样张 1、文档 1）通过（`isolated-b.log`、`isolated-clippy.log`）。
- **原生验证**：串行执行 `python scripts/windows/smoke_<名称>.py --out target/c1b/<名称>`，9 组通过（`windows.log`）。Hyperlink 验证松键激活、指针与 UIA；CheckBox 验证三态、禁用、换行和动效；RadioButton 验证内置组键盘操作、禁用选择与标记几何。Hyperlink、RepeatButton、ToggleButton、SplitButton、ToggleSplitButton、DropDownButton 覆盖全部六个[行内开关](../src/controls/switch.rs)使用样张；另跑独立 ToggleSwitch，未合并两种开关。
- **截图对照与限制**：与 C1a 的同名浅色、深色、高对比度预览、减少动效截图按实际存在的组合比较，28 对中 22 对 RGB 完全相同，包括 Hyperlink、CheckBox、RadioButton 全部 12 对。其余 6 对差异均在 DropDownButton 的箭头、菜单背板或复选标记区域，以及 ToggleSwitch 的轨道和旋转指示器区域（`screens.log`）；两次未同步动画帧，不据此声称全图一致。未测 macOS、其他 DPI、真实系统高对比度切换、触控或讲述人语音。

<a id="C1c"></a>

## 2026-12-20 · C1c 按钮外壳、重复与切换

基准 `0f3b462`，仅含本次源码变更的 Git 树 `a4b2fbc5f0d2cde175eb96514b6993bc15a92214`。Windows 11 x64 26300、150% DPI、Segoe UI、NSH 0.9.0 Windows 渲染器、rustc 1.98.0、Python 3.14.7。日志相对 `target/c1c/`。桌面测的是工作树，包含已有的 Accent、菜单材质与探针改动；另导出暂存树作隔离检查。未构建或启动 Gallery。

- **接口与回归**：[原入口](../src/controls.rs)重导出八个函数、`ButtonAppearance` 和两个重复时间常量。分别对比工作树和干净基线拆分前后的 Rustdoc，`controls` 41 项公开声明（含 29 个函数）均相同。新增[链式样式示例](../src/controls/button.rs)从原路径导入，要求 `ButtonElement` 和 `ToggleElement`。在独立副本仅把 `fluent_toggle_button` 返回类型改为 `impl IntoElement`，`cargo test -p fluent-nsh --doc fluent_button` 如期在 `.min_w()` 处报 `E0599`（`mutation.log`）。未迁移资源和宏，菜单逻辑未变，双语 README 的公开用法仍适用。
- **职责与时序**：普通按钮保留原生激活。[RepeatButton](../src/controls/button/repeat.rs)只共享按键捕获列表，仍按下即触发，独立处理重复、竞争按键、移出、失焦、动态禁用和单次 UIA Invoke；浅色、深色、高对比度预览下 500/100 ms 配置均在 1.2 秒内观测到 9 次。[ToggleButton](../src/controls/button/toggle.rs)复用文字内边距，四项外观测试随实现迁移。与 ToggleSwitch 共用[键盘监听](../src/controls/toggle_input.rs)：按钮实测 Space、Enter 按下和重复不切换，松开一次，失焦取消；开关实测 Space 松开切换。
- **原生验证**：`python scripts/windows/smoke_<名称>.py --out target/c1c/<名称>` 串行 13 次全部通过（`windows.log`）。除 Button、ToggleButton、RepeatButton（另加 `--dark`、`--high-contrast-preview`）和 ToggleSwitch 外，覆盖 Hyperlink、DropDownButton、SplitButton、ToggleSplitButton、CheckBox、Carousel、Dialog；后两项显式传 `--exe target/debug/<名称>.exe` 选择已构建的 `carousel`、`dialog`。与 C1a 的 Button 8 张、C1b 的 ToggleButton 4 张及 RepeatButton 浅色 1 张同名截图逐像素比较，13 对 RGB 完全相同（`compare.log`）。这不代表逐帧动画相同。未测 macOS、其他 DPI、真实系统高对比度切换、触控和讲述人语音。
- **工程检查**：按[验证矩阵](code-standards.md#验证矩阵)执行格式、Clippy、测试（库 80、样张 1、文档 3）、样张构建、文档及审计，另跑全目标 `cargo check`，全部通过。隔离树限定 `-p fluent-nsh -p fluent-nsh-showcase`，格式、全目标 Clippy 和测试（库 76、样张 1、文档 2）通过。Rustdoc 使用 rustup 同版工具和 `-D rustdoc::broken_intra_doc_links`，隔离树只生成库文档。使用锁文件及离线模式；`cargo deny --offline --locked check` 公告库 `9af89d8`（2026-12-11），重复依赖、未命中例外和 `pin-project-lite`、`serde`、`serde_core`、`serde_derive` 撤回警告仍在，未联网核对。

<a id="C1d"></a>

## 2026-12-20 · C1d 共享菜单与独立触发器

基准 `5bd584b`，仅含拆分源码的 Git 树 `22736e8756fa194b85b30af22b42d4e8076ae1d8`。Windows 11 x64 26300、150% DPI、Segoe UI、NSH 0.9.0 Windows 渲染器、rustc 1.98.0、Python 3.14.7。日志相对 `target/c1d/`。工作树含之前的菜单材质、Accent、ComboBox 文档和探针改动；另导出基准与暂存源码，分别编译独立样张。不构建或启动 Gallery。

- **职责与兼容性**：[控件入口](../src/controls.rs)保留原导入路径。[菜单](../src/controls/menu.rs)负责菜单行、表面、阴影、平级锚点、关闭和回焦；[下拉](../src/controls/drop_down_button.rs)持有 `FlyoutButtonSlot` 及其宏生成的构造函数，[分裂按钮](../src/controls/split_button.rs)仍独立处理两半的激活。两者各自处理开合请求。ComboBox 只改用[箭头模块](../src/controls/drop_down_chevron.rs)的同一份 SVG，不接入共享菜单。逐段核对两套基线的函数体和资源路径，Rustdoc 的 `controls` 41 项公开声明（含 29 个函数）均不变（`api.log`），双语 README 用法仍适用。
- **回归反例**：新编译示例要求菜单行保留 `MenuItemElement` 及链式样式。单独把 `fluent_menu_item` 返回值改为 `impl IntoElement`。首次共享缓存复用了较新的未破坏库，结果作废；刷新副本源文件时间并确认重编译，`cargo test -p fluent-nsh --doc fluent_menu_item` 在 `.min_w()` 报 `E0599`，重建正常版后通过（`mutation-rebuild.log`、`positive.log`）。
- **原生交互**：工作树串行运行 `python scripts/windows/smoke_<名称>.py --out target/c1d/<名称>`，`drop_down_button`、`split_button`、`toggle_split_button`、`combo_box_specimen` 全部通过（`windows.log`）。下拉菜单实测左对齐、间距、首项焦点、选择与 Escape 回焦、外部点击不穿透、UIA、入场与减少动效；禁用且受控时前三次关闭请求被拒绝，第四次接受。分裂按钮覆盖主次操作、键盘及 UIA；普通分裂按钮选 Orange 后主操作计数不增加。ComboBox 展开边界、选择与滚动通过。
- **视觉对照**：与 C1c 工作树同名截图 46/57 对 RGB 完全一致，差异涉及箭头、图标菜单和展开过程（`compare.log`）。另对基准与暂存版，等待合成画面连续 250 ms 不变，再比较触发器和菜单区域并按 Escape 验证回焦。浅色文字、浅色和深色图标、两种浅色分裂按钮共 12 对完全相同。高对比预览图标菜单开启动效时，逐像素检查不通过：双方各运行三次，**同一版本内**也各有三种画面；UIA 矩形始终为 `(54, 202, 171, 151)` 物理像素。改用 `--reduced-motion` 三对全部一致（`settled.log`、`repeat-settled.log`、`reduced.log`）。未证实动效下像素差异的具体原因，不承诺逐帧相同；后续由菜单维护者跟踪。未测向上翻转、触控、讲述人语音、真实系统高对比度、其他 DPI 和 macOS。
- **工程检查**：按[验证矩阵](code-standards.md#验证矩阵)执行格式、Clippy、测试（库 80、样张 1、文档 4）、样张构建、文档与审计，另跑全目标 `cargo check`，全部通过。隔离树限定 `-p fluent-nsh -p fluent-nsh-showcase`，格式、全目标 Clippy、测试（库 76、样张 1、文档 3）、库文档及三个菜单样张构建通过。Rustdoc 使用同版 rustup 工具链和 `-D rustdoc::broken_intra_doc_links`。使用锁文件及离线模式；`cargo deny --offline --locked check` 公告库 `9af89d8`（2026-12-11），重复依赖、未命中例外及 `pin-project-lite`、`serde`、`serde_core`、`serde_derive` 撤回警告仍在，未联网核对。

<a id="C2"></a>

## 2026-12-20 · C2 菜单开合与同步卸载

基准 `3ce828e`，仅代码、测试、样张和探针的 Git 树 `f8efc62adb0f17eeab6a9145edce2041acba3765`。Windows 11 x64 26300，150% DPI，Segoe UI，NSH 0.9.0 Windows 渲染器，rustc 1.98.0，Python 3.14.7。以下日志相对 `target/c2/`。工作树有先前的材质、Accent、探针等差异，另在隔离版上复验。不构建或运行 Gallery。

- **行为和反例**：将两个旧请求闭包原样放入 NSH `Runtime` 测试。禁用与去重、受控拒绝与重试、同步切换模式各通过两次；两个卸载用例都在回调后读属性时 panic：`a prop read or written after its owner was disposed`（`legacy.log`）。[共享开合规则](../src/controls/menu_state.rs)先通知，再按回调后的模式写回，卸载后不再读属性或写本地值。分裂按钮次半也不再对已卸载触发器启动箭头动效。加上通知早于本地写入，共五项通过。卸载是响应式作用域测试，未模拟整个窗口销毁。菜单表面与各触发器的键盘、勾选、主操作不合并；Dialog、ComboBox、建议框未接入。
- **回调与命中**：`python scripts/windows/smoke_menu_state.py --exe target/debug/menu_state.exe` 运行[单触发器样张](../showcase/src/bin/menu_state.rs)，隔离版改用该副本的探针和 `target/c2/bin/menu_state.exe`，另跑 `--reduced-motion`。三种入口均通过。普通主半和 UIA Invoke 各一次 `press`；切换主半 `on press`，随后 UIA Toggle 仅 `off`。先点击两个背景按钮证明有效，再验证外部点击只关闭、重叠菜单项只触发 `pick close`，快速开关两轮、Escape 和回焦均通过。初版日志换行使锚点移位 28 px，现固定日志区高度（`checked-work.log`、`checked-normal.log`、`checked-reduced.log`）。
- **定位与首帧**：探针将样张移近工作区底部，逐次检查首次可读菜单矩形及后续 4 DIP 间距、首项位移方向和焦点。另对隔离版做指针展开的原尺寸合成采样，浅色菜单 147×195 px，去掉上下各 12 px，距右边 15 px 处取红通道 ≥246 的像素。三种触发器向下和向上共六次，首个可见样本均为靠触发器一端 84/171 px，随后达到 171/171（`pixels.log`、`pixels/`）。这证明入场方向，不代表所有版本的半透明材质完全遮住背景文字。
- **快速切换边界**：UIA 调用返回成功不等于应用已经收到状态变化。对同一 ToggleSplitButton 样张，旧版和隔离版各做五轮不等待的连续展开、收起、展开、收起（20–47 ms），两版分别观察到相同的 1、4、2、2、2 次通知（`burst2.log`）。不保证未确认的 UIA 连发逐条送达，不归因于本次提取。正式探针在每次看到 `Expanded` 或 `Collapsed` 就反向操作，不等动画完成，断言完整回调序列。后续若要求命令级保证，由平台维护者跟踪投递路径。
- **原生与工程检查**：工作树串行运行 `python scripts/windows/smoke_<名称>.py --out target/c2/desktop/<名称>`，`drop_down_button`、`split_button`、`toggle_split_button` 全部通过（同名 `.log`）。此前曾有前台激活、F4、Alt+Down、按压取色超时；未改这些断言，单独串行复验通过，未确定间歇失败原因。覆盖浅色、深色、高对比度预览、指针、键盘和 UIA；未测真实系统高对比度、其他 DPI、触屏、讲述人语音及 macOS。
- 按[验证矩阵](code-standards.md#验证矩阵)运行格式、全目标 Clippy、测试（库 85、样张 1、文档 4）、文档、独立样张构建，另跑全目标 `cargo check` 与 Python 会话测试 9 项，通过。隔离版限定库和 Showcase，格式、全目标 Clippy、测试（81、1、3）、文档及四个相关样张构建通过。Rustdoc 使用同版 rustup 工具链及 `-D rustdoc::broken_intra_doc_links`，两套 `controls` 的 41 项声明（29 个函数）均与各自基线一致（`api.log`）。中英文 README、组件说明与导航已同步。`cargo deny --offline --locked check` 通过，仍有重复依赖、未命中例外和 `pin-project-lite`、`serde`、`serde_core`、`serde_derive` 撤回警告，未联网更新公告库。
