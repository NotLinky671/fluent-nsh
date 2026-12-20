# Fluent NSH 架构审查与渐进重构计划

2026-12-12 · `main` · `3fa30f5bd0b85eee8c04bb7f4b3b660c30f0eed9` · NSH 0.9.0

上述 SHA 是最初审查基准。第四节保留当时的实验记录；正文已按后续拆分更新部分源码路径，实施状态和验证边界以[分批计划](refactoring-plan.zh-CN.md)为准。证据分为**实验复现**、**源码确认**和**待实测**，后者不计作已发生的故障。

## 决策摘要

工作区保留核心库和 Showcase 独立样张。控件家族拆分保留 `controls` 导入路径。另一次迁移移除了旧的 `fluent_nsh::combobox` 模块：只选列表用 `fluent_combo_box`，可编辑建议用 `fluent_auto_suggest_box`，两者语义不同，不能机械替换。大型列表和动效优化以测量结果为依据。暂不增加 crate、不引入全局状态容器、不合并所有浮层。

最值得投入的地方是让相同规则只维护一份，同时保留不同控件的交互差异。下拉按钮和分裂按钮原来只共用菜单显示逻辑，C2 已将开合请求也提取为独立规则。

[直接查看分批重构计划与验收标准](refactoring-plan.zh-CN.md)

## 一、运行路径与应保留的边界

| 层次 | 当前路径和状态归属 | 建议保留的边界 |
| --- | --- | --- |
| 平台和窗口 | [根清单](../Cargo.toml#L9-L23)按平台引入后端。[窗口](../src/window.rs#L81-L198)安装主题上下文，分别保存材质请求和有效值。[主题](../src/theme.rs#L371-L462)在应用根绑定外观。 | 应用选择偏好，库封装平台、标题栏和回退。区分应用级颜色方案与每窗口上下文，不能据此承诺多窗口独立换肤。 |
| 视觉与动效 | [调色板和阴影](../src/theme.rs#L141-L207)供控件使用。[窗口内 Acrylic](../src/material.rs#L20-L87)共享颗粒纹理。 | 保留窗口背景与浮层材质的区别。按视觉含义共享资源，避免把恰好相同的时间或色值一律做成全局常量。 |
| 组件交互 | [组件入口](../src/controls.rs#L5-L46)重导出各控件；具体模块组合 NSH 元素、Fluent 样式和事件。选择类常用 `Prop` 读值并通过回调提议修改，编辑器和 Dialog 直接写入调用方传入的 `Signal`。 | 明确每个入口谁能写值、何时提交、拒绝后怎么显示。不能把所有控件都改成内部持有最终值。 |
| 导航与应用 | [NavigationView](../src/navigation_view.rs)处理断点、搜索和面板交互。 | 库提供导航、主题和窗口 API，调用方持有页面数据、路由与历史。 |
| 独立样张 | [Showcase](../showcase/Cargo.toml) 依赖核心库及 NSH。 | 通过公开 API 构建样张，窗口、布局和测试参数由样张管理。 |
| 资源 | [生成器](../scripts/generate_icons.py#L22-L88)检查快照来源目录、数量和重复项，写入索引及压缩包。[图标库](../src/icons.rs#L56-L115)单次解析目录、二分查找、按需解压。 | 资源生成与运行时查找分开。保留精确匹配，不自动替换样式或尺寸。 |

## 二、验证与取值问题

### R2 · Windows 探针的超时不能限制一次阻塞读取

**基准版本实验复现。** 旧版 `eventually` 只在进入下一次检查之前看时间。旧版 `Automation.request` 同步调用 `stdout.readline()`。用只延迟 300 ms 后返回成功的替身替换 stdout，向 `eventually` 传 50 ms 超时，实测 300 ms 后仍返回成功。若助手一直不回行，外层轮询自身无法打断读取。本实验没有启动 UIA，也没有模拟真实桌面卡死。

基准版本的按钮、普通下拉和建议框探针在创建应用后、进入清理作用域前初始化助手。构造中途失败可能留进程。按钮清理还串行执行 `automation.close()` 和 `taskkill`，前者异常会跳过后者。

**建议** 给助手通信设置独立的有限时限，传递剩余总预算，逾期后废弃本次会话，防止迟到的响应被下一条命令误用。创建进程后立即注册回收，覆盖初始化异常、无窗口、EOF、无换行、无效 JSON、关闭异常和正常退出。为超时保留命令、PID、耗时与日志位置。先用可控替身测失败路径，再用真实样张验证成功路径。

**A1 进展**　[助手通信](../scripts/windows/smoke_session.py)和[进程作用域](../scripts/windows/smoke_windows.py#L40-L70)已更新。复现、适用范围与桌面结果见 [Windows 验证记录](validation-windows.md#A1)。

### R3 · Slider 的可见刻度和吸附点在部分范围内错开

**基准实现，A4 已修复。** 原来画刻度从最小值开始，吸附以零为起点取倍数，`Ticks` 只替换步长。下表记录修复前的结果。现在[取值网格](../src/controls/slider.rs#L404-L528)与刻度共用有效最小值，见 [Windows 回归证据](validation-windows.md#A4)。

| 范围和频率 | 取样刻度 | 从刻度位置反算再吸附 | 从最小值向前一步 |
| --- | ---: | ---: | ---: |
| 0 至 100，每 20 | 20 | 20 | 20 |
| 3 至 23，每 10 | 13 | 10 | 10 |
| −3 至 17，每 10 | 7 | 10 | 10 |
| 3 至 26，每 10 | 23 | 20 | 10 |

复现方法为在独立 Rust 程序中使用基准版本的 `tick_ordinals`、`tick_fraction`、`value_at`、`effective_step`、`closest_step`、`keyboard_step` 及依赖的常量和类型。将刻度位置经 `value_at` 还原后送入 `closest_step`，对照 `keyboard_step(min, 1.0, tick, min, max)`。

**产品选择** 见 [Slider 交互规范](controls/slider.md#交互)。仅保留默认步长模式的零基点，不把未实测的 WinUI 边界行为当作兼容承诺。

## 三、架构风险与取舍

### R5 · 内部按钮存在两套行为，Dialog 回焦的保证需要说清楚

**审查基准，B2 已处理。** 原私有按钮用 `View` 模拟按钮，接收 `enabled`，半粗体，使用自管焦点。正式的 [fluent_button](../src/controls/button.rs#L63-L78) 使用 NSH Button，接收 `disabled`，[文字和外壳](../src/controls/button.rs#L135-L158)采用常规字重和原生禁用语义。[Dialog](../src/dialog.rs#L163-L181) 动态传 `!open.get()`，保留 Cancel 的引用；[Carousel](../src/carousel.rs#L206-L230) 传 `disabled = false`。主操作外观映射到 `Accent`，其余映射到 `Default`。

[Dialog 的回调](../src/dialog.rs#L26-L41)原先承诺触发器重新取得焦点，实际只在 `trigger.focus()` 后通知。NSH 0.9.0 的 `ElementRef::focus` 发送 `Command::Focus`，隐藏或禁用目标可能收不到焦点。B2 保留签名与通知时机，修订契约并修复快速重开初焦；见[异常触发器、改焦和重开实测](validation-windows.md#B2)。

### R6 · 复用菜单开合规则，保留各自的输入和浮层路径

[DropDownButton](../src/controls/drop_down_button.rs#L168) 与 [SplitButton](../src/controls/split_button.rs#L244) 改用[同一份开合规则](../src/controls/menu_state.rs)：保留[受控拒绝后允许重试](controls/drop-down-button.md#菜单开合)，回调切换模式时按返回后的值写回，同步卸载时停止。禁用后已有菜单仍可请求关闭，与只选下拉禁用时立即收起不同。[anchored_menu](../src/controls/menu.rs#L253-L381) 继续负责实际放置方向、动画作废、平级锚点、背景拦截和回焦。

[切换分裂按钮](../src/controls/split_button.rs#L257-L278) 主半激活先切换再点击，Windows [Toggle 辅助动作](../src/controls/split_button.rs#L464-L472)只切换。[RepeatButton](../src/controls/button/repeat.rs#L104-L185)按下启动并处理失焦、禁用和计时器停止。[ToggleButton](../src/controls/toggle_input.rs#L30-L81)和 [ToggleSwitch](../src/controls/toggle_switch.rs#L526-L544)已共用松键提交，[Hyperlink](../src/controls/hyperlink.rs#L53-L131)则捕获按键后激活链接。不要把这些操作归并到统一的点击处理器。

[复选框](../src/controls/checkbox.rs#L220-L244)存在三态中断策略，[下拉箭头](../src/controls/drop_down_chevron.rs#L111-L166)有独立队列与延续任务。保留任务所属组件作用域。单选组选项的[按键与单个 Tab 停点](../src/controls/radio/group_layout.rs#L145-L198)也应独立于默认 NSH 自定义布局。

### R7 · 区分只选下拉和自动建议

| 入口 | 实际路径 | 兼容要求 |
| --- | --- | --- |
| [fluent_combo_box](../src/controls/combo_box.rs#L255-L359) | NSH `select`，固定选项，选中行对齐，内部控制打开和动画。支持按字符定位，无可编辑搜索字段。 | 保留[已选行松手收起](../src/controls/combo_box.rs#L469-L482)、禁用收起、分组和短窗口滚动。 |
| [fluent_auto_suggest_box](../src/controls/auto_suggest_box.rs#L155-L180) | 原生输入框搭配[自管浮层](../src/controls/auto_suggest_box.rs#L761-L775)，接受自由文本。箭头高亮写回文字，提交与编辑回调分开。 | 维持 [重排、同名和移除规则](controls/auto-suggest-box.md#L109-L119)。同名行按出现序号区分，外部只收到文字。需要稳定业务 ID 时另加入口，不能直接给已有公开结构增加必填字段。 |

只选框键入字符用于定位，不编辑文本；自动建议允许提交自由文本。

[建议框](../src/controls/auto_suggest_box.rs#L396-L413)在 `on_text_change` 返回时据当前行数决定是否打开。[同步效果](../src/controls/auto_suggest_box.rs#L203-L227)仅在已打开时根据行列表清理，空列表稍后收到异步结果不会自行触发首次展开。现有[样张](../showcase/src/bin/auto_suggest_box.rs#L233-L247)同步提供结果。应写明当前边界，若要支持异步，需同时处理乱序结果、主动关闭、失焦、禁用和清空。不能仅在列表变为非空时强制打开。涉及 IME、粘贴和程序写回的[回声过滤](../src/controls/auto_suggest_box.rs#L229-L244)要先测量原生事件顺序。

### R8 · 编辑器状态和平台偏好需要独立管理

[双编辑器](../src/text_input.rs#L103-L169)保留 RichEdit 宿主并恢复 UTF-16 选区，非活动编辑器隐藏、禁用、清空可见值。[FieldControl](../src/form.rs#L56-L109)关联当前编辑器、标签与错误提示。

应在 [ToggleSwitch 独立样张](../showcase/src/bin/toggle_switch.rs)中验证运行时切换减少动效的行为。

[应用主题](../src/theme.rs#L371-L406)读取对比度快照，`bind_appearance` 跟随应用请求。[macOS 窗口](../src/window.rs#L247-L297)有减少透明度通知，[Windows 窗口](../src/window.rs#L214-L229)按版本检查支持情况，[菜单](../src/controls/menu.rs#L301-L306)首次定位时再读透明设置，[侧栏](../src/navigation_view.rs#L607)依赖展开状态重新计算。不要把这些路径混作全局实时更新。先分平台验证启动、打开中切换、重开和读取失败，再决定是否需要统一的窗口级偏好通知。保留用户材质选择，避免回退后丢失原偏好。

### R9 · 可维护性和性能候选

- **模块责任**。[controls.rs](../src/controls.rs) 原来约两千行。C1b 把链接、行内开关、复选框和单选组移到私有模块，C1c 将按钮家族拆出，C1d 将[共享菜单](../src/controls/menu.rs)和[下拉触发器](../src/controls/drop_down_button.rs)拆出。入口只保留模块声明、导出和共用透明色。C1a 让[单选布局](../src/controls/radio/group_layout.rs#L14)和 [ToggleSwitch](../src/controls/toggle_switch.rs#L13)直接引用[共享焦点样式](../src/controls/interaction.rs)，[建议框](../src/controls/auto_suggest_box.rs#L21)与只选下拉改用[独立的选中条参数](../src/controls/selection_pill.rs)。[RepeatButton](../src/controls/button/repeat.rs) 复用[按钮外壳](../src/controls/button.rs)，切换按钮和开关共享[松键提交逻辑](../src/controls/toggle_input.rs)。
- **两种开关**。[fluent_switch](../src/controls/switch.rs#L12-L75)基于 `nsh_base::switch`，固定行标签。`fluent_toggle_switch` 以 [Toggle 与拖动预览](../src/controls/toggle_switch.rs#L438-L544)组合，支持标题及状态文字。DropDownButton、Hyperlink、Repeat、Split、ToggleButton、ToggleSplit 六个样张仍调用前者。不能直接删除或替换后假定位置、名称、Tab 顺序不变。
- **可复用文案**。Dialog、Carousel、[表单](../src/form.rs#L26-L31)、[导航](../src/navigation_view.rs#L455-L465)、[建议框](../src/controls/auto_suggest_box.rs#L528-L544)含固定英文，涉及可见文字和读屏。若面向多语言应用，优先给默认文案增加可选覆盖和格式化入口。保留默认英语和旧签名，不强制宿主采用某个翻译框架。
- **确定发生的额外工作**。`nsh-core` 0.9.0 的 `Prop::get` 和 `get_untracked` 使用 `T::clone`。只选下拉[取标题](../src/controls/combo_box.rs#L275-L282)时会复制选项向量。可改成对应的借用读取，只克隆命中的标题，保留跟踪语义，避免在借用范围内调用外部回调。频率是依赖变化时，并非每帧。
- **先测再改**。建议框[生成全部行](../src/controls/auto_suggest_box.rs#L131-L153)并用 [scroll + each](../src/controls/auto_suggest_box.rs#L568-L589)挂载，按键线性定位，滚动依赖已挂载的行引用。Slider [三套刻度条](../src/controls/slider.rs#L824-L870)在外层隐藏、各自生成序号，每条上限 512。轮播多页时构造 [5 份轨道](../src/carousel.rs#L129-L152)保证循环接缝。这些实现有成本，也有明确用途，尚无用户可感卡顿的测量证据。

## 四、审查基准验证记录

按 [PR 模板](../.github/pull_request_template.md)和[验证矩阵](code-standards.md#验证矩阵)记录。基准为文首 SHA，开始时工作区干净，仅新增本次两份中文设计文档，未提交。Windows 10.0.26300.0 x86_64，Rust 1.98.0 MSVC，Cargo 包装器 1.102.0，cargo-deny 0.20.2。未进行视觉验收，DPI、主题和渲染器不适用。

| 检查 | 本次结果 |
| --- | --- |
| `cargo fmt --all --check`、`cargo check --workspace --all-targets --locked` | 通过。工作区只做编译检查及静态分析。 |
| `cargo clippy -p fluent-nsh --lib --tests --locked -- -D warnings`、`cargo clippy --workspace --all-targets --locked -- -D warnings` | 均通过。 |
| `cargo test -p fluent-nsh --lib --locked` | 73 通过，0 失败。不能证明平台事件或真实绘制。 |
| `cargo doc -p fluent-nsh --no-deps --locked` | 库文档通过。没有验证整个工作区的 Rustdoc。 |
| `cargo deny --locked check` | 联网审计四类通过。[pin-project-lite 0.2.18](../Cargo.lock) 和 [serde、serde_core、serde_derive 1.0.229](../Cargo.lock) 被标为已撤回版本，按当前策略仅警告。已有锁文件仍可构建，撤回本身不能证明存在安全漏洞。另有重复版本警告，以及 [两条例外](../deny.toml#L12-L17) `RUSTSEC-2026-0192` 和 `RUSTSEC-2026-0620` 未命中。先前离线尝试缺 Apple/macOS 依赖。当前 [serde_json](../Cargo.lock) 为 1.0.157，[旧记录](validation-windows.md#autosuggestbox-审核修复)描述的 1.0.154 结果不能外推。 |
| 定向实验 | 超时替身与 Slider 纯函数结果分别见 R2、R3。 |
| 未运行 | 未跑 workspace 全套测试、Showcase 原生探针、真实 IME、讲述人、macOS 桌面、性能基准和图标归档重建。没有做生产代码破坏实验。风险按下份计划的批次与责任领域跟踪。 |
