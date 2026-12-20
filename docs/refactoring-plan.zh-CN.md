# Fluent NSH 分批重构计划

2026-12-12 · 基于 `3fa30f5bd0b85eee8c04bb7f4b3b660c30f0eed9` · [架构审查与实验依据](architecture-review.zh-CN.md)

**A1、A2、A4、B2、C1a 至 C1d、C2 已完成 Windows 验证，B1 的验证边界见下表。** 每个编号都是可以独立评审、验证和撤回的改动。分工按子系统写，不假设已有人员排期。第一批完成的标准是测试能发现真实回归、已知偏差有明确结论。移动文件和行为变化分开提交。

## 路线与依赖

| 顺序 | 编号与责任领域 | 前置条件 | 完成标志 |
| --- | --- | --- | --- |
| [Windows 已验证](validation-windows.md#A1) | A1 探针通信和清理 | 无 | 助手卡住也能超时退出，失败保留诊断，无遗留进程 |
| [Windows 已验证](validation-windows.md#A2) | A2 独立交互夹具 | 桌面验收依赖 A1 | 独立验证弹窗、输入和轮播 |
| [Windows 已验证](validation-windows.md#A4) | A4 Slider 取值 | 纯函数测试可立即做，原生验收依赖 A1 | 刻度与吸附规则有明确决定，正负偏移范围与端点均有测试 |
| [主体已验证](validation-windows.md#B1) | B1 选择输入 API | A1 | 已验证只选和自动建议的常规交互，真实 IME、粘贴及异步结果未验证 |
| [Windows 已验证](validation-windows.md#B2) | B2 内部按钮和 Dialog | A1、A2 | 两处均已迁移，已删除私有按钮，回焦通知与实际焦点分别验证 |
| [C1a](validation-windows.md#C1a)、[C1b](validation-windows.md#C1b)、[C1c](validation-windows.md#C1c)、[C1d](validation-windows.md#C1d) 已验证 | C1 控件模块边界 | 固定 B1、B2 的公共表面，避免同文件并行编辑 | 从调用方看导入、构造、返回类型及行为不变 |
| [Windows 已验证](validation-windows.md#C2) | C2 菜单开合 | C1 的菜单边界 | 开合请求只维护一份规则，触发器保留各自输入路径 |
| 按证据投入 | D1 平台与无障碍、D2 性能 | 相关测试可用，先记录基线 | 按测量选择改动，未通过的场景保留明确限制 |

A2、A4 的规则核对可以并行。涉及同一源码文件的变更串行，独立 worktree 分开日志。不要把 A 组的修复推迟到目录重排后。没有明确需求时，完成 A 至 C 即可停止，不把 D 组研究自动变成重写任务。

## A · 先让验证可信，再处理已发现的偏差

### A1 · 给 Windows 探针设置真正的截止时间（R2）

- [Automation 与 eventually](../scripts/windows/smoke_session.py) 负责助手通信与等待。沿用现有脚本入口和输出目录。以单调时钟传递剩余预算，区分命令超时、助手退出、解析错误与断言失败。不要只在同步读完后检查时间。
- 先用本地替身测正常回复、超时回复、半行后停住、EOF、无效 JSON 和启动失败。超时后终止并回收助手，下一会话不能读到旧回复。再测试助手关闭异常时仍回收应用。验证外层总预算时容许操作系统调度与单独的清理预算。
- 在 [Button](../scripts/windows/smoke_button_specimen.py#L566-L572) 和 [AutoSuggestBox](../scripts/windows/smoke_auto_suggest_box_specimen.py#L38-L43) 试点统一进程作用域，分别覆盖正常、构造失败、断言失败。确认只有本次启动的进程被回收，再分组迁移其余调用方。保留现有失败截图、stderr 和 UIA 快照。
- **反例**。让助手在写出半行后停住。旧读取需由独立看门狗限时结束，新实现应自行超时并报告命令。只增加 `sleep` 或只包一层轮询均不满足要求。

[进程作用域](../scripts/windows/smoke_windows.py)已覆盖独立样张入口。见[无窗口回归测试](../scripts/windows/test_smoke_session.py)和[本次验证范围](validation-windows.md#A1)。

### A2 · 补充独立交互夹具（R5、R7）

- 在 Showcase 中分别验证 Dialog、TextInput 和 Carousel。直接调用公开 API，将调用方提供的背景隐藏与播报逻辑和库行为分开记录。
- 原生探针支持传入当前产物路径，记录二进制来源、构建命令和基准版本，防止读到旧程序。
- **反例**。对同一背景控件依次断言打开前存在、模态打开时不可访问、关闭后恢复。若控件一开始就不存在，测试必须失败。

### A4 · 明确 Slider 的取值网格（R3）

1. 先在[纯函数测试](../src/controls/slider.rs#L1375-L1440)补可见刻度反算，记录 `3..23 / 10` 的中点 `13 → 10` 与 `−3..17 / 10` 的 `7 → 10`。对照 WinUI 的 `Ticks` 和 `StepValues`，记录差异与产品选择。
2. 推荐 `Ticks` 按有效最小值确定基点，保留原先 `StepValues` 的零基点。将有效范围、基点、步长和不足一格的尾端规则交给同一组纯函数，分别接入轨道、拖动、键盘与辅助技术。若选择沿用参考实现的差异，记录明确限制与相应回归用例，不能把当前行为当作已对齐。
3. 验收范围包含非整倍数和小数、负数、反序、无效频率、水平与垂直、Home/End、翻页和反向一步。保留拖动期间 `change`、一次有效松手一次 `commit`、禁用或取消不提交、拒绝后回到外部值。运行 [Slider 探针](../scripts/windows/smoke_slider_specimen.py)，对照数值、像素和 UIA，单独说明兼容性影响。

## B · 稳定调用方能看到的行为

### B1 · 只选下拉与自动建议（R7）

只选使用 `fluent_nsh::controls::fluent_combo_box`，自由文本建议使用 `fluent_nsh::controls::fluent_auto_suggest_box`。见 [B1 验证](validation-windows.md#B1)。

| 测试场景 | 应守住的行为 |
| --- | --- |
| 只选 | 空列表、无值、分组、短窗口滚动、已选行松手关闭、按字符定位、禁用收起、拒绝回写不改变外部选值。 |
| 建议 | 方向键高亮、按 Enter 提交一次、自由文本、同名项、重排、移除、禁用、失焦后按压、IME 与粘贴。新结果延迟到达时记录现状，新增异步支持另立任务。 |

单独评估 `fluent_switch` 与 `fluent_toggle_switch`。本批保留两者，说明行内标签与标题加状态文案、拖动能力和类型差异。未来迁移时逐个检查六个样张的开关名称、截图坐标、可点击区域和焦点顺序，避免机械替换。

### B2 · 迁移私有按钮并核实回焦（R5）

- **先轮播**。`Previous` 和 `Next` 各自调用正式 `Default` 按钮，禁用值为 `false`。验证 0、1、2、3 页，快速反向与首尾切换，指针、键盘和 UIA 每次只翻一页，预览卡不进入读屏树。保留[动画重定向](../src/carousel.rs#L90-L128)。
- **再弹窗**。`Cancel` 用 `Default`，主操作用 `Accent`，禁用值随 `!open.get()` 变化。保留元素引用、关闭动画和防重复确认。验证进入时焦点、Tab 循环、Escape、确认一次、退出时禁用、快速重开、减少动效和高对比度。比较常规字重与原半粗体、间距、焦点环和截图，外观差异单独记录。
- **回焦另交付**。分别测试触发器存在、隐藏、禁用、卸载、确认回调主动转移焦点。区分已请求回焦与确认获得焦点，依据测试修订回调契约或新增可验证的入口。保留现有签名。用 A2 夹具验证模态背景隔离。不能凭 `focus()` 调用证明读屏成功。
- 两处调用方都通过后已删除根模块私有按钮。不迁移导航标题栏、建议框辅助按钮或自带特殊命中的按钮。回焦通知表示已尝试，成功与否通过焦点事件确认。见[重开反例与回焦验证](validation-windows.md#B2)。

## C · 逐步拆分内部实现

### C1 · 让 controls 入口以导出为主（R6、R9）

保留 `src/controls.rs` 文件与现有 `controls::*` 路径，在同级目录增量整理私有模块。下面是建议职责，不强制建立空目录。

| 顺序 | 拆分边界 | 迁移注意事项 |
| --- | --- | --- |
| C1a | 焦点样式、按键识别、选择指示条参数 | 已移入私有模块 [interaction](../src/controls/interaction.rs) 和 [selection_pill](../src/controls/selection_pill.rs)。只共享无状态规则，保留各自的事件注册和触发时机。 |
| C1b | 链接、旧开关、复选框和单选组 | 已拆出[链接](../src/controls/hyperlink.rs)和[行内开关](../src/controls/switch.rs)，[复选框](../src/controls/checkbox.rs)和[单选组](../src/controls/radio.rs)各自持有入口；[内置布局](../src/controls/radio/group_layout.rs)直接使用 `RadioOption` 私有字段。 |
| C1c | 按钮外壳、重复、切换 | [按钮模块](../src/controls/button.rs)持有 `ButtonSurface`、`button_chrome`、内边距和文字样式。[重复按钮](../src/controls/button/repeat.rs)保留按住重复；[切换按钮](../src/controls/button/toggle.rs)与 ToggleSwitch 共用[松键提交逻辑](../src/controls/toggle_input.rs)。编译示例验证具体返回类型和链式样式。 |
| C1d | 菜单项、锚点、下拉触发器、分裂触发器 | [共享菜单](../src/controls/menu.rs)持有菜单项、表面、阴影、定位和关闭路径。[下拉](../src/controls/drop_down_button.rs)和[分裂](../src/controls/split_button.rs)触发器各自处理输入与开合请求；[箭头](../src/controls/drop_down_chevron.rs)保留动效任务作用域。见[验证记录](validation-windows.md#C1d)。 |

每一步单独检查重导出、可见性、相对资源路径、宏生成的符号、Rustdoc 链接和调用方编译。跟随实现移动对应私有测试，外部调用例子仍从旧路径导入。若实际维护成本没有下降，停止进一步分层。

### C2 · 提取菜单状态，保持触发器独立（R6）

已从两个调用方提取[内部开合状态](../src/controls/menu_state.rs)。`Some` 由外部持有，`None` 才用本地状态，`default_open` 只初始化一次。重复目标不回调，禁用时阻止新展开，已有菜单仍可请求关闭。保留两份旧实现的模式切换语义：先发请求，再按回调后的模式决定是否写入本地；受控拒绝后允许重试。同步卸载后停止读写，见[回归对照和独立探针记录](validation-windows.md#C2)。

按 [DropDownButton](../scripts/windows/smoke_drop_down_button.py)、[SplitButton](../scripts/windows/smoke_split_button.py)、[ToggleSplitButton](../scripts/windows/smoke_toggle_split_button.py) 分别验证首帧向上或向下、遮挡与事件隔离、外部点击不穿透、快速开关、回焦和读屏操作。普通主半、切换主半、UIA Toggle 的回调序列各自断言。不把 Dialog、Select 或建议框接入该状态。

## D · 有明确证据再投入

### D1 · 系统设置、文案和跨平台覆盖（R8、R9）

- 先给对比度、减少动效、透明度写一张启动读取、运行时通知、下次打开读取、读取失败回退的矩阵。对照菜单、导航、窗口和正在播放的控件。单独验证 macOS 减少透明度、Windows 高对比度、系统偏好实际变更与预览参数。先修订真实支持边界，证实需要时再共享通知。
- 涉及中文应用接入时，优先允许覆盖 Dialog 取消、导航、轮播和表单读屏文案。验证中文长文本、UTF-16 选区、原生输入法组字和讲述人，保留默认英文。不要直接扩展调用方可用结构体字面量构造的公开类型。
- 将两份清单中重复锁定的 `nsh-core` 和 `nsh-base` 版本移到 `[workspace.dependencies]` 是独立低风险维护项。保留 `default-features = false` 和平台限定，比较迁移前后两平台依赖特性和锁文件。单独核对未命中的审计例外。发布前复核已撤回的 `pin-project-lite` 和 `serde` 系列版本，评估兼容的定向更新，检查两平台依赖树并重跑审计。将锁文件更新与 NSH 升级分开。

### D2 · 性能测量和停止条件（R7、R9）

| 对象 | 输入与测量 | 优先尝试及约束 |
| --- | --- | --- |
| 只选下拉 | 10、1,000、10,000 行，首开、改值、替换数据、查标题 | `with` 与 `with_untracked` 替换整表克隆，只复制选中标题。保留 NSH 虚拟行。 |
| 建议框 | 20、500、5,000 条，混合行高、禁用和同名，连续输入与长按方向键 | 分开统计生成行、构建节点、定位、首帧。先优化已测瓶颈。若用虚拟列表，须解决未挂载项的滚动和高亮，不能静默截断调用方数据。 |
| Slider 与轮播 | 刻度关闭、单侧、双侧、512 上限，轮播 2、10、100 页 | 记录节点数量与布局时间。先验证只构建可见刻度，再评估轮播轨道。保留双页回绕、预览和快速反向。 |
| 图标 | 固定目录，冷启动、首次查找、重复查找 | 区分索引解析、名称查找和 SVG 解压，避免未测量就把所有 SVG 常驻内存。 |

同一设备、优化构建、DPI、窗口和数据集，冷启动分开记录。预热后每个交互场景建议至少采样 30 次，记录中位数、P95、峰值内存及节点数。先跑重复基线估算噪声。收益不能稳定超过波动、常用小列表变慢或破坏焦点和无障碍时，保留原实现。这里没有声称任何加速比例。

## 每批验收和退出规则

按[工程规范](code-standards.md#验证矩阵)及 [PR 模板](../.github/pull_request_template.md)记录。每批明确 SHA、变更范围、受影响调用方、旧行为或破坏对照、结果、未验证平台和回退单位。公开行为变化同步中英文 README、组件专题及子系统导航。每批独立撤回，不把重命名、逻辑修改和大段文件搬迁混在一起。

本地常用的快速检查如下，`<bin>` 替换成实际受影响样张名。新增夹具只有落地后才可使用。

```text
cargo fmt --all --check
cargo test -p fluent-nsh --lib --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo check --workspace --all-targets --locked
cargo doc -p fluent-nsh --no-deps --locked
cargo build -p fluent-nsh-showcase --bin <bin> --locked
```

按范围运行对应独立探针，记录实际可执行文件、DPI、主题和日志。完整工作区构建、测试、文档和依赖审计由已有 CI 及发布流程覆盖，涉及平台或公共行为时还需对应原生验证。仅有编译结果、过往截图或替身测试时不得标记桌面通过。
