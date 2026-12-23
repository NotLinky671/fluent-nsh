# RichEditBox

可编辑富文本。WinUI 的 `Microsoft.UI.Xaml.Controls.RichEditBox` 在可滚动字段内提供带格式的文档编辑；本库把文本文档、选区和格式状态交给 Native Shell 的 `EditorSession`，在其上补齐 Fluent 标题、外壳、状态和主题排版。`change` 是文档变化通知，不是受控的 `String` 提案。

实现位于 [`src/controls/rich_edit_box.rs`](../../src/controls/rich_edit_box.rs)，独立样张是 [`showcase/src/bin/rich_edit_box.rs`](../../showcase/src/bin/rich_edit_box.rs)，Windows 探针是 [`scripts/windows/smoke_rich_edit_box.py`](../../scripts/windows/smoke_rich_edit_box.py)。参考：[WinUI RichEditBox 概览](https://learn.microsoft.com/en-us/windows/apps/design/controls/rich-edit-box)、WinUI 主题模板快照 [`144a053` 的 RichEditBox_themeresources.xaml](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/CommonStyles/RichEditBox_themeresources.xaml)。本轮没有在本地渲染 WinUI 对照。

## 入口

```rust,ignore
use fluent_nsh::controls::{
    RichEditBoxSettings, fluent_rich_edit_box, rich_edit_session_with_text,
};

let editor = rich_edit_session_with_text("First paragraph\nSecond paragraph");
let changes = editor.clone();
fluent_rich_edit_box(
    "Description",
    editor,
    RichEditBoxSettings::new()
        .placeholder("Start writing")
        .spell_check(true)
        .min_height(72.0),
    move |_| { /* observe changes through the shared session */ },
)
```

签名：`fluent_rich_edit_box(header: impl Into<Prop<Option<SharedString>>>, editor: EditorSession, settings: RichEditBoxSettings, change: impl Fn(&EditorSession) + 'static) -> View`。`header` 可为 `None`、空串、静态字符串或被 `Prop` 包装的字符串。**编辑器的权威状态在共享 `EditorSession` 中**，构造时传入其克隆，回调也收到该会话的克隆；它不是需要 `change` 写回的字符串提案。文档编辑、命令调用和程序化替换都可以触发通知。`change` 由调用方持有，库只保存回调句柄，不接管会话生存期。

`settings` 是 `Copy + Default`，所有字段都是 `Prop` / 计算值，构建器设置初始值；后续可传响应式信号或在闭包中组合多个值。

## 会话与纯文本辅助

`pub type RichEditSession = EditorSession`。对需要列表、嵌套结构、事务、HTML 粘贴或细粒度观察的调用方，直接使用 NSH 的 `EditorSession` API；本模块只是在共享类型上提供常用入口，不另造一套文档模型。

| 函数 | 行为 |
| --- | --- |
| `rich_edit_session() -> EditorSession` | 创建带 starter schema / plugins 的空编辑会话。 |
| `rich_edit_session_with_text(text: &str) -> EditorSession` | 按换行拆成纯文本段落（空行保留为空段）并创建会话。 |
| `rich_edit_plain_text(&EditorSession) -> String` | 用 `\n` 连接顶层文档文本，只投影纯文本，不含格式。 |
| `rich_edit_set_text(&EditorSession, text: &str)` | 用纯文本段落替换整篇文档，接受 LF / CRLF / CR；保留 schema 与插件，清除原有格式块，重置选区到开头并清空历史。 |
| `rich_edit_set_selection(&EditorSession, from: u32, to: u32)` | 按文档位置设置并钳制选区；NSH 文档位置以 UTF-16 编码单元计。 |
| `rich_edit_toggle_mark(&EditorSession, mark: &str) -> bool` | 切换选区格式；插入点处保存待输入格式，选中文本时即时应用。schema 不认识的 mark 返回 `false`。 |
| `rich_edit_is_mark_active(&EditorSession, mark: &str) -> bool` | 查询当前选区或插入点待输入格式是否启用该 mark；未知 mark 返回 `false`。 |

内置 starter schema 的 mark 名称：`bold`、`italic`、`underline`、`strike`、`code`、`link`、`highlight`。NSH 原生编辑器提供键盘快捷键、输入法、剪贴板、撤销 / 重做与在固定高度字段内滚动；本模块不拦截它们。

## 属性

| 字段 | 类型 / 默认值 | 说明 |
| --- | --- | --- |
| `placeholder` | `Prop<SharedString>` / `""` | 空文档时显示的占位符；为空则不画。 |
| `readonly` | `Prop<bool>` / `false` | 禁用编辑但保留字段存在、焦点与文本选择能力，可复制。 |
| `disabled` | `Prop<bool>` / `false` | 禁用外观、不能聚焦或编辑；与 `readonly` 正交。 |
| `spell_check` | `Prop<bool>` / `true` | 映射到 NSH `auto_correct`；关闭会禁用它。不等同于原生拼写检查波浪线或建议菜单。 |
| `selection_color` | `Option<Prop<Hsla>>` / `None` | 给定具体颜色时覆盖选区高亮；未设时用当前主题强调色。不是亮暗自适应对。 |
| `font_size` | `Prop<f32>` / `14.0` | 根文档基准字号，DIP。 |
| `font_family` | `Option<Prop<SharedString>>` / `None` | 未设则继承壳字体；给定字体应用到根文档。 |
| `character_spacing` | `Prop<f64>` / `0.0` | 1/1000 em，按基准字号换算为固定 DIP 偏移。 |
| `foreground` | `Option<Prop<AdaptiveColor>>` / `None` | 静止态文字色；悬停或聚焦切主题墨色，禁用切禁用色。 |
| `min_width` | `Prop<f32>` / `64.0` | 字段最小宽度，DIP。 |
| `min_height` | `Prop<f32>` / `32.0` | 字段最小高度，DIP。 |

归一化保持无效排版输入安全：非有限或负的宽度 / 高度回退为默认值，非有限、零或负的字号回退 14，非有限字距按 0 处理。`min_width` / `min_height` 为 0 是允许的。

## 结构、状态与主题

非空标题在字段上方占一行（14 DIP、行高 20 DIP、Normal），与字段间隔 8 DIP；空标题折叠。字段为圆角 4 DIP、内边距 1 DIP 的共享 TextBox 输入外壳；内容区在其内留白上 5 / 下 6 / 左 10 / 右 6 DIP。根容器 `w_full`，宽度随父布局。自然高度至少为 `min_height`，随文档增长；要固定高度，只调用 `.h(px(N))`（例如 220 或 112），让 NSH 编辑器在字段内滚动。不要在固定高度后再链 `.h_full()`，它会覆写先前高度。

- **背景与边框**：复用 [`text_field.rs`](../../src/controls/text_field.rs) 的 `field_outline`。静止为 `control_fill` 的渐变高架环；悬停为 `control_fill_hover`；聚焦为 `surface`，底部 2 DIP 主题强调线不改变布局；禁用为 `control_fill_disabled` 与禁用文字 / 边框。状态即时切换，组内焦点与本地悬停都参与解析。
- **标题与正文**：标题可用时用主题墨色，禁用则 `disabled_text`。正文默认继承根主题墨色；自定义 `font_family`、字号、字距写到根文档。`foreground` 仅静止生效；悬停或聚焦使用主题墨色（与 TextBox 的模板状态行为一致），禁用用 `disabled_text`。
- **占位符**：当文档为空，编辑区绘制 `placeholder`，编辑后消失；只读且空时仍可见。占位符不是文档内容，不进入纯文本投影。
- **样式映射**：`paragraph` 继承根样式；`heading` 为 Semibold，`heading[level=1..6]` 按基准字号取比例并设上限 28 / 24 / 20 / 18 / 16 DIP；`codeBlock` 用 Consolas、主题墨色、圆角 4 DIP 的 subtle 填充与内边距；`blockquote`、列表 marker 用 muted。mark 中 `bold` / `italic` / `underline` / `strike` 映射字重和装饰；`code` 为 Consolas 强调色、淡填充与圆角；`link` 为强调色下划线；`highlight` 在亮色用 `#fff3a3`，暗色用 `#6b5a00`。其余 schema 节点和 mark 由 NSH 默认样式处理。
- **选区 / 光标**：未设 `selection_color` 时使用当前调色板的 focus 色；自定义值按具体 `Hsla` 原样用于亮 / 暗盘。选区文字用与高亮对比度更高的白色或黑色重绘：默认亮盘白字、暗盘黑字，自定义选区按 `Hsla::readable_text()` 取色，高对比度预览的黄选区为黑字。实现不依赖 NSH 的选区前景 API（它只有高亮背景）：向共享 `EditorSession` 注入一个私有 inline decoration 插件，只给选区范围内的 span 加 Tailwind 文字色类，不改写文档 mark 或调用方插件。高亮另加 1 DIP 同色 outline，补住字形右侧的 side bearing，避免最后一个字被高亮切掉。光标用正文墨色。主题随应用 `Appearance` 更新，根样式与各 part style 由响应式闭包重算。

## 无障碍与动效

- 字段外壳由原生编辑框提供可访问角色，内部浏览器 / 编辑区暴露为可编辑 `Edit`。可访问名称优先取非空标题，否则取占位符；辅助文本来自文档内容。**UIA `Value` 可能保持空串**（原生编辑器的暴露限制），使用名称、帮助文本、只读标志、动作和像素核对，不把 `Value` 当文档读取接口。文档内容以共享 session 的纯文本投影为准。
- `readonly(true)` 与 `disabled(true)` 都使编辑器只读 / 不可编辑；`disabled` 还去掉可聚焦性并应用禁用外观。UIA `IsEnabled` 在该宿主可能仍为真，探针以 `IsKeyboardFocusable` / `readonly`、输入和像素验证实际状态。没有新增自定义 Tab 停点，编辑区由 NSH 处理焦点与快捷键。
- **动效验收**：见上述固定版本的 WinUI 主题模板。其中 `CommonStates`（Disabled / PointerOver / Focused）的所有 Storyboard 只有 `ObjectAnimationUsingKeyFrames` + `DiscreteObjectKeyFrame KeyTime="0"`，没有时长型补间或 `BrushTransition`；实现因此不加入背景、边框、文字、字号或高度的过渡。所有状态、尺寸和文档重绘即时落到新帧；`--reduced-motion` 与 light 截图逐字节相同。模板的 Focused 状态切换边框资源，本库用共享外壳在同一底部带画 2 DIP 强调色，避免改变盒子几何。此走查来自上游 XAML 与本机探针，不是 WinUI 逐帧录像对照。

## 已知偏差与未覆盖

- **文档 API 不同**：WinUI 通过 `ITextDocument` / `ITextSelection`、`Document` 属性、事件与格式类型提供完整富文本域；本库直接共享 NSH `EditorSession`。本轮只包装纯文本创建 / 投影 / 替换、选区和 7 个 starter mark，格式化样式表中另有标题 / 代码块 / 引用等映射，但未提供一套模仿 WinUI 文档对象的 API。没有声称完整覆盖 WinUI 全部富文本编辑功能、自定义 IME 扩展或所有剪贴板格式。
- **spell_check ≠ 拼写检查 UI**：仅映射 NSH 自动更正开关；不绘制波浪线、不提供候选菜单，也不实现 WinUI `IsSpellCheckEnabled` 的全部行为。
- **选区文字色依赖本控件的插件**：选中字形反色来自 `fluent_rich_edit_box` 安装的私有 inline decoration 插件。共享会话若同时交给其他 RichEditor 视图，它们也会读到该 decoration，但只有本控件挂载时才会安装 / 更新；同一会话上挂两个本控件且选区色不同时，最后安装的颜色会统一作用于该文档状态。直接自建 `RichEditor` 或绕过本控件的视图没有这层文字色。文字色是具体 Tailwind 颜色类，不是动态主题 token；`selection_color` 变化会重建插件，主题切换由 `dark:` 变体处理。高对比度预览靠调色板对比度选黑字，不代表真实系统高对比度资源。
- **无清空按钮 / 格式工具栏**：裸模板本来不内建工具栏，样张的 Bold / Italic / Underline / Strike / Code 是调用方按钮调用 `rich_edit_toggle_mark`；未新增 TextBox 式清空按钮。WinUI `Paste` / `Copy` / `Cut`、只读限制、撤销 / 重做等由 NSH 编辑器提供；若目标应用另行禁用命令，需通过 `EditorSession` 自行配置。
- **颜色与排版近似**：`foreground` 是调用方静止覆盖，悬停 / 聚焦按模板切主题墨色；`selection_color` 是单一具体颜色，不是按亮暗变化的资源对。`character_spacing` 为固定点偏移；NSH 负责字体回退、字形和滚动条外观。高对比度探针使用库内 `with_high_contrast_preview()` 调色板，不代表实测了 Windows 系统高对比度主题。
- **无原生动画参考**：模板快照只支持离散状态，未做 WinUI 实际运行录像；Gallery 的固定版本链接没有在本地成功取回，因此不把某张 Gallery 截图当验收基准。样张布局参考概览中的标题、占位符、只读、自定义字体和颜色用例。
- **验证边界**：原生探针仅运行 Windows 11 x64、150% DPI、Segoe UI（另用 Arial 的只读字段）、NSH 0.9.0 Canvas。只在独立样张中投递窗口消息、`PrintWindow(PW_RENDERFULLCONTENT)` 与 UIA，不占用系统鼠标 / 键盘；未验证真实指针和键盘、触控、输入法、屏幕阅读器、macOS、其他 DPI 或真实系统高对比度。

## 验证

- **10 项单元测试**：默认值、全属性构建器、空 / 纯文本会话、`set_text` 段落替换、选区与 mark 命令对共享会话的修改、受支持节点 / mark 与根样式映射、无效排版归一化，以及选区文字色的对比度选择、decoration 覆盖选区范围、切换颜色时插件幂等替换。逐个 mark 的键盘与剪贴板行为由 NSH 提供，不由这些单测证明。
- **原生非交互探针**：`python scripts/windows/smoke_rich_edit_box.py --exe target/debug/rich_edit_box.exe --out target/rich-edit-box-probe`，退出 0。它抓取四外观和画廊亮 / 暗，检查背景、主题 / 自定义选区色、自定义蓝色前景、UIA 文本与只读标志、几何和重绘；还检查选中字形为白 / 黑反色、高亮内没有残留正文墨色、亮边越过最后一列字形，并在画廊双击选中 `toolbar` 重跑同一组像素断言。详细数据见[最终 Windows 验证记录](../validation-windows.md#richeditbox)和 `target/rich-edit-box-notes/probe.log`。
