# RichEditBox

可编辑富文本。WinUI 的 `Microsoft.UI.Xaml.Controls.RichEditBox` 在可滚动字段内提供带格式的文档编辑；本库把文本文档、选区和格式状态交给 Native Shell 的 `EditorSession`，在其上补齐 Fluent 标题、外壳、状态和主题排版。`change` 是文档变化通知，不是受控的 `String` 提案。公式是同一文档里的结构节点；`RichEditMathMode::MathOnly` 打开 UnicodeMath 线性输入与自动构建，`SetMathML` / `GetMathML` 与三种语法的转换也都接到这个会话上。结构化光标可以进入分数、根号、角标、大运算符上下限与矩阵单元，并在公式自己的 AST 上编辑，不修改显示它的像素。

实现位于 [`src/controls/rich_edit_box.rs`](../../src/controls/rich_edit_box.rs)（数学模式与自动构建在 [`src/controls/rich_edit_math.rs`](../../src/controls/rich_edit_math.rs)，结构化编辑的输入插件与工具栏命令在 [`src/controls/rich_edit_math_edit.rs`](../../src/controls/rich_edit_math_edit.rs)，不依赖 NSH 的 AST 编辑器在 [`src/math/editor/mod.rs`](../../src/math/editor/mod.rs)）。独立样张是 [`showcase/src/bin/rich_edit_box.rs`](../../showcase/src/bin/rich_edit_box.rs)，数学样张是 [`showcase/src/bin/rich_edit_math.rs`](../../showcase/src/bin/rich_edit_math.rs)，结构化编辑样张是 [`showcase/src/bin/rich_edit_math_editor.rs`](../../showcase/src/bin/rich_edit_math_editor.rs)，Windows 探针是 [`scripts/windows/smoke_rich_edit_box.py`](../../scripts/windows/smoke_rich_edit_box.py)、[`scripts/windows/smoke_rich_edit_math.py`](../../scripts/windows/smoke_rich_edit_math.py) 与 [`scripts/windows/smoke_rich_edit_math_editor.py`](../../scripts/windows/smoke_rich_edit_math_editor.py)。数学子系统见[数学编辑子系统](../subsystems/math-editing.md)与[数学格式与转换](../subsystems/math-formats.md)。参考：[WinUI RichEditBox 概览](https://learn.microsoft.com/en-us/windows/apps/design/controls/rich-edit-box)、WinUI 主题模板快照 [`144a053` 的 RichEditBox_themeresources.xaml](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/CommonStyles/RichEditBox_themeresources.xaml)。本轮没有在本地渲染 WinUI 对照。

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
| `rich_edit_insert_math(&EditorSession, &MathExpression) -> bool` | 在插入点插入公式节点，或替换选区；节点类型由 `MathExpression::display_mode()` 决定。一次普通 transaction：单步撤销、触发监听、插入后光标停在公式之后。 |
| `rich_edit_insert_math_block(&EditorSession, &MathExpression) -> bool` | 无论模式如何都插入为独立块级公式。 |
| `rich_edit_selected_math(&EditorSession) -> Option<MathExpression>` | 当选区正好覆盖一个公式节点时返回它；插入点或普通文本返回 `None`。 |
| `rich_edit_is_math_selected(&EditorSession) -> bool` | 选区是否正好覆盖一个公式。 |
| `rich_edit_replace_math(&EditorSession, &MathExpression) -> bool` | 就地替换选中公式的源码，保留前后文本；行内与块级可互换。替换后按**新文档**中的实际位置重建选区：行内公式留下插入点，块级公式整枚选中。 |
| `rich_edit_delete_selection(&EditorSession) -> bool` | 删除选区；覆盖公式时整枚删除。 |
| `rich_edit_undo` / `rich_edit_redo(&EditorSession) -> bool` | 走 NSH 会话历史的撤销 / 重做，插入 / 替换 / 删除公式都是普通历史步骤。 |
| `rich_edit_save_document(&EditorSession) -> Value` / `rich_edit_restore_document(&EditorSession, &Value) -> bool` | 保存 / 恢复文档、选区与插件状态的 JSON。公式从 `source` 属性恢复，不是像素；数学模式也是插件状态的一部分。 |
| `rich_edit_math_mode(&EditorSession) -> RichEditMathMode` | 当前数学模式，默认 `NoMath`。模式属于会话：同一会话的多个视图一致，控件重建不丢，保存 / 恢复带回。 |
| `rich_edit_set_math_mode(&EditorSession, RichEditMathMode) -> bool` | 切换数学模式；**真正的切换会清空内容、选区与撤销 / 重做历史**（WinUI `SetMathMode` 语义）。设置相同模式返回 `false` 且什么都不改，重渲染 / 主题变化不会误清。 |
| `rich_edit_get_mathml(&EditorSession) -> Result<String, MathError>` | 当前公式的 MathML 3。当前公式 = 选中的一枚，否则光标所在 / 紧邻的一枚，否则文档唯一的一枚；没有单一当前公式时返回空串（官方对多行公式的行为）。不改文档、选区、焦点或历史；非 `MathOnly` 返回 `MathError::ModeOff`。 |
| `rich_edit_set_mathml(&EditorSession, &str) -> Result<bool, MathError>` | 用 MathML 3 替换当前公式（没有则插入光标处），一次 transaction，连续调用是替换不是追加。解析或排版失败时返回错误并保持文档、选区与历史不变；非 `MathOnly` 返回 `MathError::ModeOff`。 |
| `rich_edit_set_unicode_math(&EditorSession, &str) -> Result<bool, MathError>` | 库扩展：用线性 UnicodeMath 替换当前公式，节点保存键入的线性原文。两种模式都可用（显式 setter，不依赖自动构建）。 |
| `rich_edit_get_unicode_math` / `rich_edit_get_latex(&EditorSession) -> Result<String, MathError>` | 库扩展：当前公式的线性写法 / 规范 LaTeX；没有单一当前公式时为空串。 |
| `rich_edit_insert_math_input(&EditorSession, &str, MathInputSyntax) -> Result<bool, MathError>` / `rich_edit_replace_math_input(…)` | 按 LaTeX / UnicodeMath / MathML 读入，检查可排版后插入或替换；失败返回 `MathError`，不改文档。 |
| `rich_edit_math_in_syntax(&EditorSession, MathInputSyntax) -> Option<String>` / `rich_edit_math_mathml` / `rich_edit_math_linear` | 选区正好覆盖一枚公式时按指定语法写出，否则 `None`。 |
| `rich_edit_save_document_text` / `rich_edit_restore_document_text` | 同上，JSON 字符串形式，便于写入文件或设置存储。 |
| `rich_edit_math_caret(&EditorSession) -> Option<(usize, MathSelection)>` | 公式内部结构光标的活动状态：文档中公式节点的起始位置，加上公式 AST 内的 `anchor` / `head`。外部插入点、公式整枚被选或只读 / 禁用状态返回 `None`；它是内部位置，不是第二份文档。 |
| `rich_edit_is_editing_math(&EditorSession) -> bool` | 是否正由结构光标编辑公式。`rich_edit_leave_math` 不修改公式，只把光标放回外面的文档。 |
| `rich_edit_math_command(&EditorSession, MathCommand) -> bool` | 工具栏 / 宿主用的命令入口。`MathCommand` 含 `Typed(char)`、`Structure(StructureKind)`、`Wrap(WrapKind)`、`AddMatrixRow` / `AddMatrixColumn` / `DeleteMatrixRow` / `DeleteMatrixColumn`、`ReleaseStructure` 与 `Exit`。无活动公式或命令不适用时返回 `false`。 |
| `rich_edit_math_source(&EditorSession) -> Option<(String, MathSyntax)>` | 当前一枚公式（包括正在结构化编辑的）实际保存的输入原文与语法；与返回规范 LaTeX 的 `rich_edit_get_latex` 不同。 |
| `rich_edit_math_wake(&EditorSession) -> Option<Signal<u64>>` | 活动结构光标的移动 / 选区变化信号，未进入公式时为 `None`；宿主的状态行用它更新，不必轮询或把文档写成受控值。 |

内置 starter schema 的 mark 名称：`bold`、`italic`、`underline`、`strike`、`code`、`link`、`highlight`。NSH 原生编辑器提供键盘快捷键、输入法、剪贴板、撤销 / 重做与在固定高度字段内滚动。公式没有活动结构光标时本模块不拦截它们；有结构光标时，输入插件接管公式内部的方向、制表、删除与选区按键，其他修饰键组合仍交给 NSH，退出公式后恢复原生文本编辑。

`rich_edit_plain_text` 用 NSH 的纯文本格式写出器，因此公式按 `$…$` / `$$…$$` 投影，与 `MathExpression::plain_text()` 一致；没有公式时与旧行为相同。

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

## 公式

公式是本库扩展的 schema 节点，不是 WinUI 的 OMML 文档对象：WinUI 把公式放在 `RichEditBox` 内部的数学段落里，本库把公式做成两个原子节点，和段落、图片一样走同一套 transaction、历史与序列化。

| 节点 | 位置 | 行为 |
| --- | --- | --- |
| `mathInline` | 段落内的行内原子节点 | 与文字同排，随段落换行；左右方向键跨过它，退格 / 删除整枚移除 |
| `mathBlock` | 段落之间的块级原子节点 | 独占一行并居中，块级选区整体选中；可从上下相邻位置选中 |

节点属性：`source`（原文，唯一权威数据：LaTeX、UnicodeMath 或 MathML）、`syntax`（`latex` 默认 / `unicodemath` / `mathml`）、`display`（`inline` / `block`）、`version`（当前 `1`）。Phase 1 文档只有 `source` / `display`，仍按 LaTeX 加载。源码始终在文档里，画布、缓存中的 `Painter` 和任何渲染结果都不是文档数据；保存 / 恢复读的是 `source`。非 LaTeX 语法在排版前经 `MathExpression::resolved()` 转成 LaTeX，但转换不写回节点。

绘制由 `fluent_rich_edit_box` 安装的私有 `NodeView` 完成：它和 [`MathBlock`](math-block.md) 共用 `crate::math` 的排版与画布，读取字段的响应式字号与前景色，公式被选中时改用选区底色与高对比度文字色。两枚节点类型在 `editor_styles` 里以 `mathInline` / `mathBlock` 映射到行内 `align-middle` 与块级容器样式，因此行内公式与前后文本同基线，块级公式不与相邻段落重叠。

编辑行为：

- 插入公式是普通 transaction（`state.selection().replace_with`），所以是单步撤销、触发 `change` 监听、插入后光标落在公式之后。
- 选中公式用 `NodeSelection`，也可用鼠标点中；`rich_edit_selected_math` 只在选区正好覆盖一整枚公式时返回它。
- 选区覆盖公式时删除、替换都会移除整枚节点；跨文本 + 公式的选区一次性替换成新内容。
- 替换可以跨类型：行内公式换成块级公式会拆分所在段落，块级换成行内则包进一个段落。两种转换都会移动节点，所以替换后的选区由 transaction 的 mapping 与**新文档**里的节点位置共同决定，不复用替换前的位置——否则会选到相邻段落或越界 panic。
- 只读 / 禁用沿字段整体状态：`readonly` 与 `disabled` 下不能打字，也不能插入或删除公式。
- 与选区反色插件共存：公式的内联 decoration 不会把公式 span 当成普通文本，公式仍按节点选中态绘制。

### 数学模式

`RichEditMathMode` 有 `NoMath`（默认）与 `MathOnly` 两种取值，属于会话（NSH 插件状态），不属于控件：同一会话的多个视图一致，控件重建不丢，随保存 / 恢复的 JSON 带回。`NoMath` 下键入的 `1/2` 永远是文本，只有显式公式 API 才会插入公式。`MathOnly` 下把完整表达式在边界处构建为公式节点：**在表达式后键入空格**、粘贴单行公式（MathML 或 UnicodeMath 文本）、调用显式 setter。回车、Tab、光标移开不构建；`1/`、`x^`、`√(`、`(a+b`、`\fra` 等未完成输入留在文本里，继续输入或退格即可。`1/23` 在空格前一直走文本，所以 `23` 能完整进入分母。

`rich_edit_set_math_mode` 的真正切换会清空内容、选区与撤销 / 重做历史（与 WinUI `SetMathMode` 相同）；设置相同模式是无操作，所以重渲染、主题切换、恢复文档都不会误清。开启数学模式后 starter 的排版替换关闭了会吃掉数学字符的几条（`1/2 → ½`、上标数字、`*`、`+/-`、`!=`、左右箭头）。构建是一次 transaction，并用 `close_history` 成为独立历史事件：输入 `1/2`、空格构建后，撤销一次回到线性 `1/2`，再撤销一次才清掉输入，重做两步依次恢复。选中一枚公式后直接键入字符，会把它换回 UnicodeMath 线性源码并继续编辑。CJK 输入法组合中的文本不会进入文档，提交前不会被转换。详见[数学编辑子系统](../subsystems/math-editing.md)。

### MathML 与格式转换

`rich_edit_get_mathml` 只读地返回当前公式（选中一枚 → 光标所在或紧邻的一枚 → 文档唯一一枚）的 MathML 3；没有单一当前公式（多段落、多枚公式、空文档）时返回空串，对应 WinUI 对多行公式的返回。`rich_edit_set_mathml` 在 `MathOnly` 下用 MathML 替换当前公式、没有则插入光标处，一次 transaction，连续调用不会追加；非数学模式下这两个调用返回 `MathError::ModeOff`（对应 `E_INVALIDARG`）。`rich_edit_set_unicode_math` / `rich_edit_get_unicode_math` / `rich_edit_get_latex` 与 `rich_edit_insert_math_input` / `rich_edit_replace_math_input` / `rich_edit_math_in_syntax` 是库扩展的转换入口，读写 LaTeX、UnicodeMath 与 MathML；能读入但无法排版的输入同样被拒绝，文档不被改成错误文本。三种语法的支持范围、上限与往返保证见[数学格式与转换](../subsystems/math-formats.md)。

格式转换的 MathML 读取使用 `roxmltree`（真实 XML 解析，非正则），接受默认命名空间与 `mml:` 等自定义前缀，拒绝 DTD / 外部实体 / 未知元素 / 超长或过深文档；写出总是带标准命名空间。`mathcolor` 记为显式字面颜色（亮 / 暗主题都不变），未指定颜色的公式继承主题前景。引擎仍是 KaTeX 的 19 个 OFL 字体而非系统 Cambria Math：接受 UnicodeMath / MathML 的语义，但字形与度量与 WinUI 不逐像素一致。

已知限制：没有可视化数学工具栏（画廊的转换区块用普通 `TextBox` 输入源码，再调用下面的真实 API，结构编辑样张的按钮是库扩展演示）；剪贴板跨进程粘贴为纯文本回退，不携带公式节点；NSH 的 HTML 复制用 `data-tex` 标记，跨应用粘贴不会还原成公式。

### 结构化编辑：在公式内部放置真实光标

`fluent_rich_edit_box` 安装的 `MathNodeView` 除了画公式，还承载一个 typed 的内部结构光标。它读取同一套 `crate::math::editor` 几何：画布上的字形 / 分数线 / 根号 / 矩阵单元位置与点击命中测试共用这份几何，没有把 LaTeX 源串画出来充当可编辑内容。点击分数分子、分母、根号被开方体、根指数、上下标、大型运算符的上下限或矩阵的某个单元，就把光标放到对应的 `MathSlot`。上下方向键在竖直结构间移动，左右键在文本位置与结构边界间移动；`Tab` / `Shift+Tab` 走过下一个 / 上一个槽，`Home` / `End` 到当前槽两端。到公式外围边界后，左右键离开公式回到正文的前面 / 后面；起点没有可删内容时 `Backspace` 退出公式，`Enter` 放到公式后面，`Escape` 先退回外层槽，在根槽再退出结构编辑；没有下一个槽时 `Tab` 交给 NSH 导航到下一个控件。导航到无可移动目标的边界仍交还宿主；删除键与剪贴板快捷键在结构光标有效时不会交还。`Backspace` / `Delete`（含 `Ctrl` 等修饰键变体）始终由公式编辑器消费：内部有可删目标就按结构化删除；没有可删目标的 `Delete` 与 `Ctrl+Delete` 是无操作，不会删除整枚公式；折叠的 `Backspace` 在根起点退出正文。`Ctrl` 或 `Mod` + `A` / `C` / `X` 也始终由公式编辑器消费：A 选整枚公式内部，C 仅复制非空内部选区，X 仅在复制成功后删除内部选区；折叠选区的 C / X 保留公式与原剪贴板、不产生复制。除上述删除键外，其他 `Ctrl` / `Mod` 组合与 Alt、Meta 组合仍交回宿主。

内部位置由从根到当前槽的子节点 / 结构角色路径与槽内偏移组成（最多 64 层），不是文档的字节偏移；`rich_edit_math_caret` 返回公式节点的文档起点与 AST 内的 `anchor` / `head`，文档本身仍只有一枚带原文属性的公式节点。`MathMove`、`MathCaretStop`、`MathGeometry`、`MathPosition`、`MathSelection` 与 `MathStep` 等纯类型从 `crate::math` 公开，供宿主构建自己的命令或读出，不应依赖屏幕像素反推位置。

| 输入（结构光标活动时） | 行为 |
| --- | --- |
| 可打印文本、`Typed(char)` | 在当前内部选区写入字符；没有选区时插入到光标处。一次编辑是一个 `TransactionOrigin::Input` transaction，并 `close_history`，所以撤销一次只撤这一步。 |
| `Backspace` / `Delete` | 结构光标有效时由本控件接管，包括 `Ctrl` 等修饰键变体。内部可删除时，删去内部选区或相邻字符 / 结构；没有可删目标时 `Delete` / `Ctrl+Delete` 是无操作并被消费，不会把整枚公式交给宿主删除；折叠选区的 `Backspace` 在公式起点退出到正文。`Backspace` 删去分子中的最后一个字符不会把整枚公式换成源文本。 |
| 方向键、`Home` / `End`、`Tab` / `Shift+Tab` | 同一公式内的导航；Shift 与左右键扩展内部选区，移动 / 选区变化递增 `rich_edit_math_wake` 信号。 |
| `Ctrl+A` / `Cmd+A`、复制 / 剪切 | 结构光标有效时这些快捷键均被消费。A 选中整枚公式的内部内容；C 仅在内部选区非空时把片段复制为 `$…$` 的 LaTeX 文本及 HTML 片段，X 仅在复制成功后删除该内部选区。折叠选区的 C / X 不复制、不删除、不替换原剪贴板，也不会让宿主复制或剪切整枚公式。 |
| 粘贴 | 仅在结构化光标有效时接管。空白或多行内容交给宿主默认粘贴；单行 `$…$` / `$$…$$` 按 LaTeX 读入，以 `<` 开头按 MathML，其余按 UnicodeMath。可读入的 AST 插入当前内部选区；UnicodeMath 解析失败时按普通文本插入，LaTeX / MathML 解析失败时也交还宿主。 |

工具栏或宿主用 `MathCommand` 与 `rich_edit_math_command`：`Structure` 可在当前槽插入或包裹为 `Fraction`、`SquareRoot`、`Root`、`Superscript`、`Subscript`、`Matrix { rows, columns }`、`Integral`、`Sum`、`Product`、`Limit`、`SubSuperscript` 或 `Delimiter(Parentheses / Brackets / Braces / Vertical)`；`Wrap` 把前面的原子包成分数 / 上标 / 下标；矩阵命令在光标所在的矩阵内增加一行 / 列，或删去光标所在的那一行 / 列，拒绝删掉唯一的行或列。命令结果是一份重新解析规范结构树的公式，再定位到目标新槽。`ReleaseStructure` 是库扩展：把公式按 UnicodeMath 重写并把 `syntax` 存为 `unicodemath`，结构不变、原文格式改变，撤销会连原 LaTeX 输入格式一起恢复；它不添加新节点。`Exit` 把光标放回正文。画廊第 7 区块是调用这些真实 API 的小型工具栏演示，不是 WinUI 默认工具栏。

结构编辑的边界与原文格式：

- 进入公式不改节点、不产生历史。直接键入 / 删除会保持该节点原有的 `syntax`，并用同一格式的规范书写更新 `source`：LaTeX、UnicodeMath 与 MathML 各自写回对应格式的规范源文本，不切到另一种格式。不编辑时 `rich_edit_math_source` 与保存 / 恢复都保留最初输入、`syntax`、`display` 与会话的数学模式；显式 `ReleaseStructure` 才把格式切换为 UnicodeMath。
- `MathExpression::source` 仍是唯一文档数据，内部选区和光标是会话视图状态，不进文档节点属性；离开再进入、失焦与回焦不改公式。失焦会隐藏画布光标但保留内部位置，回到字段后继续。
- 每次内部操作都通过 `active_focus` 核对结构光标：公式节点仍存在、文档选区仍是该节点的节点选区，并指向同一节点；模式切换或 `rich_edit_set_mathml` 等外部替换后，旧光标不能继续操作新公式。`rich_edit_math_caret` 仅在核对通过时报告位置；随后点击从当前几何重建。内部选区是相对 AST 的，不会指向已被移除的旧节点。
- `readonly` 与 `disabled` 拒绝放置结构光标和所有改写；恢复可编辑后从真实点击重新进入。普通文本输入与快捷键、公式整枚选中之后的删除 / 替换 / 撤销 / 重做继续走共享 `EditorSession`，不因内部光标存在而另存一份文档。
- 结构编辑器从宿主的文本输入回调取得已提交文本；原生探针只发送 posted 文本，未自动化真实输入法的组合窗口。`Ctrl+C` / `Ctrl+X` 将内部选区写成 `$…$` 文本及 HTML `<code>` 片段，不携带可编辑 AST；原生探针只在剪贴板原本为空时通过 Win32 接口写入哨兵，用剪贴板序列号与文本核对折叠 C/X 不写入、非空选区 C 写入 `$a$`，最后仅清除仍归测试所有的内容。原剪贴板非空（含纯文本、图片、文件、富文本或私有格式）或无法安全确认时跳过真实剪贴板用例，不调用 `EmptyClipboard` 或覆盖内容。

完整可运行例子见 [`rich_edit_math_editor.rs`](../../showcase/src/bin/rich_edit_math_editor.rs)：点击分数与根号各槽、在嵌套分数 / 根号里打字、上下移动与 Tab 巡槽、在 2×2 / 3×3 / 2×3 矩阵中按单元编辑并增删行列、在混排正文中退出 / 重入公式，以及一个“先选结构、再输入”的命令工具栏。

限制（Phase 3 及以外）：没有 OMML、RTF 公式、可编辑的 MathML 树、完整的 UnicodeMath / MathML 布局属性保真，也没有结构化拖放或公式图片替代文本编辑；撤销按整次键入 / 命令提交，不是按键逐字符的内部重放池。

## 无障碍与动效

- 字段外壳由原生编辑框提供可访问角色，内部浏览器 / 编辑区暴露为可编辑 `Edit`。可访问名称优先取非空标题，否则取占位符；辅助文本来自文档内容。**UIA `Value` 可能保持空串**（原生编辑器的暴露限制），使用名称、帮助文本、只读标志、动作和像素核对，不把 `Value` 当文档读取接口。文档内容以共享 session 的纯文本投影为准。
- `readonly(true)` 与 `disabled(true)` 都使编辑器只读 / 不可编辑；`disabled` 还去掉可聚焦性并应用禁用外观。UIA `IsEnabled` 在该宿主可能仍为真，探针以 `IsKeyboardFocusable` / `readonly`、输入和像素验证实际状态。没有新增自定义 Tab 停点，编辑区由 NSH 处理焦点与快捷键。
**数学的无障碍与动效**：公式在文档里以原文参与纯文本投影与序列化，画布是节点视图，可访问文本来自源码而不是排好的几何；结构光标由画布绘制，没有为每个槽另造一个 UIA 元素，屏幕阅读器不能像读 WinUI 的公式结构那样逐个朗读分子 / 分母。MathOnly 的自动构建、模式切换、结构编辑与 MathML 替换都在触发它们的同一次状态更新里完成，没有补间动画——官方 Gallery 样例只给出 `SetMathMode` / `GetMathML` 调用，没有过渡时长或曲线证据。模式 / 转换探针保留 `--reduced-motion` 与普通主题的像素比较；结构编辑探针本次只跑默认外观，画布光标的减少动效没有独立截图对照。真实屏幕阅读器与输入法组合窗口未自动化。
- **动效验收**：见上述固定版本的 WinUI 主题模板。其中 `CommonStates`（Disabled / PointerOver / Focused）的所有 Storyboard 只有 `ObjectAnimationUsingKeyFrames` + `DiscreteObjectKeyFrame KeyTime="0"`，没有时长型补间或 `BrushTransition`；实现因此不加入背景、边框、文字、字号或高度的过渡。所有状态、尺寸和文档重绘即时落到新帧；`--reduced-motion` 与 light 截图逐字节相同。模板的 Focused 状态切换边框资源，本库用共享外壳在同一底部带画 2 DIP 强调色，避免改变盒子几何。此走查来自上游 XAML 与本机探针，不是 WinUI 逐帧录像对照。

## 已知偏差与未覆盖

- **文档 API 不同**：WinUI 通过 `ITextDocument` / `ITextSelection`、`Document` 属性、事件与格式类型提供完整富文本域；本库直接共享 NSH `EditorSession`。本轮只包装纯文本创建 / 投影 / 替换、选区和 7 个 starter mark，格式化样式表中另有标题 / 代码块 / 引用等映射，但未提供一套模仿 WinUI 文档对象的 API。没有声称完整覆盖 WinUI 全部富文本编辑功能、自定义 IME 扩展或所有剪贴板格式。
公式是本库扩展的 schema 节点，不是 WinUI 的 OMML 文档对象：WinUI 把公式放在 `RichEditBox` 内部的数学段落里，本库把公式做成两个节点，和段落、图片一样走同一套 transaction、历史与序列化。Phase 3 在这些节点自己的 AST 上增加真实的结构光标与矩阵单元编辑，仍未实现 OMML、RTF 公式、可编辑的 MathML 树或 WinUI 的可视化数学工具栏。细节见[数学排版子系统](../subsystems/math-rendering.md)、[数学编辑子系统](../subsystems/math-editing.md)与[数学格式与转换](../subsystems/math-formats.md)。
- **数学模式与 MathML 的声明偏差**：① WinUI `SetMathMode` 连设相同模式也会清空，本库相同模式是无操作（返回 `false`），只有真正的切换才清空内容、选区与撤销 / 重做历史；② WinUI `SetMathML` 遇到坏 MathML 会清空文档，本库保持文档、选区、历史与选择不变并返回 `MathError`；③ `GetMathML` 对多行公式返回空串，本库把它定义为「没有单一的当前公式」（空文档、多段落、多枚公式、选区跨多枚），光标落在某一枚公式上时仍返回那一枚；④ 自动构建只在空格、粘贴与显式 setter 触发，不在每个字符、回车、Tab 或失焦时触发；⑤ 超过 4096 字节的 MathML 改存其规范 LaTeX（MathML 读入上限仍是 1 MiB）；⑥ 排版字体是 KaTeX 的 19 个 OFL 字体而非系统 Cambria Math，字形与度量不逐像素一致。
- **spell_check ≠ 拼写检查 UI**：仅映射 NSH 自动更正开关；不绘制波浪线、不提供候选菜单，也不实现 WinUI `IsSpellCheckEnabled` 的全部行为。
- **选区文字色依赖本控件的插件**：选中字形反色来自 `fluent_rich_edit_box` 安装的私有 inline decoration 插件。共享会话若同时交给其他 RichEditor 视图，它们也会读到该 decoration，但只有本控件挂载时才会安装 / 更新；同一会话上挂两个本控件且选区色不同时，最后安装的颜色会统一作用于该文档状态。直接自建 `RichEditor` 或绕过本控件的视图没有这层文字色。文字色是具体 Tailwind 颜色类，不是动态主题 token；`selection_color` 变化会重建插件，主题切换由 `dark:` 变体处理。高对比度预览靠调色板对比度选黑字，不代表真实系统高对比度资源。
- **无清空按钮 / 格式工具栏**：裸模板本来不内建工具栏，样张的 Bold / Italic / Underline / Strike / Code 是调用方按钮调用 `rich_edit_toggle_mark`；未新增 TextBox 式清空按钮。WinUI `Paste` / `Copy` / `Cut`、只读限制、撤销 / 重做等由 NSH 编辑器提供；若目标应用另行禁用命令，需通过 `EditorSession` 自行配置。
- **颜色与排版近似**：`foreground` 是调用方静止覆盖，悬停 / 聚焦按模板切主题墨色；`selection_color` 是单一具体颜色，不是按亮暗变化的资源对。`character_spacing` 为固定点偏移；NSH 负责字体回退、字形和滚动条外观。高对比度探针使用库内 `with_high_contrast_preview()` 调色板，不代表实测了 Windows 系统高对比度主题。
- **无原生动画参考**：模板快照只支持离散状态，未做 WinUI 实际运行录像；Gallery 的固定版本链接没有在本地成功取回，因此不把某张 Gallery 截图当验收基准。样张布局参考概览中的标题、占位符、只读、自定义字体和颜色用例。
**验证边界**：原生探针仅运行 Windows 11 x64、150% DPI、Segoe UI（另用 Arial 的只读字段）、NSH 0.9.0 Canvas。只在独立样张中投递窗口消息、`PrintWindow(PW_RENDERFULLCONTENT)` 与 UIA，不占用系统鼠标 / 键盘；结构化编辑探针的坐标点击、按键与逐字文本来自样张布局和投递输入，不是实体键盘回放。带修饰键的回归通过 `AttachThreadInput` 连接目标 UI 线程，临时调用 `GetKeyboardState` / `SetKeyboardState` 后投递 `WM_KEYDOWN`，并恢复原状态；不调用 `SendInput` 或物理输入。剪贴板回归只在原始剪贴板为空时运行：在同一把 `OpenClipboard` 锁内确认 `EnumClipboardFormats` 为空后才写入哨兵；清理前再次核对 `GetClipboardSequenceNumber` 与哨兵文本，若测试期间出现其他写入者则保留新内容。非空或忙碌时报告跳过，不清空、不覆盖原剪贴板。未验证真实指针和键盘、触控、输入法、屏幕阅读器、macOS、其他 DPI 或真实系统高对比度。

## 验证

- **327 项单元测试**（`cargo test -p fluent-nsh --lib --locked`；按名过滤 `math` 150 项、`controls::rich_edit_box` 66 项）：默认值、全属性构建器、空 / 纯文本会话、`set_text` 段落替换、选区与 mark 命令对共享会话的修改、受支持节点 / mark 与根样式映射、无效排版归一化、选区文字色的对比度选择 / decoration 范围 / 换色幂等，以及公式插入后整枚选中、选中公式替换与删除、行内→块级与块级→行内双向替换后的选区与撤销、块级公式独占一块并可撤销、含公式文档保存与恢复、坏源码仍留存在文档里、没有公式 schema 的会话拒绝插入、公式前后打字不破坏公式与选区反色插件。数学部分覆盖三种语法的读写与往返（15 条语料）、MathML 命名空间 / 实体 / 坏 XML / 超长 / 过深上限、UnicodeMath 子集与未完成输入、默认 `NoMath` 与切换清空历史、相同模式无操作、模式随保存恢复、恢复进另一会话后仍按文档模式继续构建、两个会话互不影响、`1/2` 空格构建与撤销 / 重做链、`1/23` 分母增长、键入覆盖公式回到线性、CJK 组合文本不构建、`SetMathML` 替换不追加且坏 MathML 保持文档、`GetMathML` 无单一公式时为空；第二轮审核的四处修复各有一条回归（块级公式覆盖后键入顺序、光标只在真正贴着公式时才替换、上下标子节点个数必须精确、`mfenced` 默认分隔符保留与不足时重复最后一个、非空选区只替换选区而不碰相邻公式）。第三阶段新增 70 项，本轮 P1 审核的两条键盘所有权修复各补 1 项回归，共 72 项：AST 位置、槽与矩阵几何、命中 / 导航 / 选区、键入 / 删除、结构命令、撤销 / 重做与光标恢复、只读 / 禁用 / 模式失效、语法保留与 ReleaseStructure、保存 / 恢复，以及结构编辑插件的复制 / 剪切 / 粘贴。本轮新增回归覆盖根行末折叠光标的 Delete / Ctrl+Delete 为无操作且保持公式与位置，以及分数分子折叠光标的 C / X 保持公式、剪贴板与内部位置（非空选区 C 的正向对照仍复制 `$a$`）。逐个 mark 的键盘与剪贴板行为由 NSH 提供，不由这些单测证明。
- **原生非交互探针**：`python scripts/windows/smoke_rich_edit_box.py --exe target/debug/rich_edit_box.exe --out target/rich-edit-box-probe`，退出 0。它抓取四外观和画廊亮 / 暗，检查背景、主题 / 自定义选区色、自定义蓝色前景、UIA 文本与只读标志、几何和重绘；还检查选中字形为白 / 黑反色、高亮内没有残留正文墨色、亮边越过最后一列字形，并在画廊双击选中 `toolbar` 重跑同一组像素断言。详细数据见[最终 Windows 验证记录](../validation-windows.md#richeditbox)和 `target/rich-edit-box-notes/probe.log`。
- **公式探针**：`python scripts/windows/smoke_math_block.py --exe target/debug/math_block.exe --out target/math-block-probe` 退出 0，其中编辑区一段依次验证插入行内公式、选中整枚、替换、删除、撤销、重做、保存、清空与恢复，再选中行内公式替换成块级公式，确认不崩溃、新公式整枚选中、删除后其余文本完好；四种外观下都跑这段。数据见[最终 Windows 验证记录](../validation-windows.md#mathblock)。
- **数学编辑探针**：`python scripts/windows/smoke_rich_edit_math.py`（默认 `--exe target/debug/rich_edit_math.exe --out target/rich-edit-math-probe`）退出 0。它只投递窗口消息并按位置点击，运行 `showcase/src/bin/rich_edit_math.rs --probe` 的固定夹具：真实键入 `1/2` + 空格构建、`4^2`、`x_1`、`(a+b)/(c+d)`、`1/23`，未完成的 `1/` 与 `x^` 仍是文本；撤销 / 重做逐步核对；分数、上标、根号、矩阵按几何断言（分数线两侧都非空、上标高于基线、根号覆盖被开方体、矩阵行列数）；`Set MathML` / `Clear formula` 与画廊亮暗 MathML 代码区；`NoMath` / `MathOnly` 切换清空与历史、保存 / 恢复、只读 / 禁用拒绝输入、四种外观与减少动画下的像素比较。数据见[最终 Windows 验证记录](../validation-windows.md#richeditboxmath)。
- **结构化数学编辑探针**：`python scripts/windows/smoke_rich_edit_math_editor.py --exe target/debug/rich_edit_math_editor.exe --out target/rich-edit-math-editor-probe`。此前三次独立启动均退出 0；剪贴板安全修正后的最终版本再次运行退出 0（非空真实剪贴板下按设计跳过会写入剪贴板的子用例）。它投递窗口消息（修饰键通过目标线程临时键盘状态提供，见上），用 `PrintWindow(PW_RENDERFULLCONTENT)` 与 UIA 核对固定夹具；真实剪贴板用例仅在原剪贴板为空时运行，非空时报告跳过并保持原样：点击分数 / 根号 / 矩阵单元、嵌套输入、上下移动、Backspace、工具栏上标、增删行列、只读 / 禁用拒绝、模式切换清空、混排正文退出重入、ReleaseStructure 与撤销恢复原文格式、保存 / 恢复，以及 SetMathML 替换后旧光标失效而新公式仍可编辑。还加载 `Probe sum` 的 `a+b` 在根行末发 Delete / Ctrl+Delete，核对 LaTeX、原文、内部位置不变且继续键入得到 `a+bc`；原剪贴板为空时加载 `Probe fraction`，在分子折叠光标发 C / X，核对公式、哨兵剪贴板与位置不变，再用 Shift+Right 选 `a` 发 C，核对写入 `$a$` 且公式不变；随后仅当剪贴板序列号与文本仍指向测试写入的 `$a$` 才恢复空状态。非空原剪贴板不进入这段用例。探针只跑默认外观；数据与截图见[第三阶段 Windows 验证记录](../validation-windows.md#richeditboxmath-phase3)和 `target/rich-edit-math-editor-probe`。
- **数学样张**：`cargo run -p fluent-nsh-showcase --bin rich_edit_math -- --light` 打开与 Gallery 对应的 Math Mode、Working with MathML，以及标注为库扩展的格式转换与模式切换区块；全部按钮调用上面的真实 API，不预置公式节点。
