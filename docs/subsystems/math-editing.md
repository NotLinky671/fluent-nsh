# 数学编辑子系统

WinUI 的 `RichEditBox` 有 `RichEditMathMode`：默认 `NoMath` 是普通富文本，`MathOnly` 把键入的线性 UnicodeMath 读成公式。本库把同一套模式、自动构建与 MathML 读写加到共享 `EditorSession` 上，文档模型仍是 Phase 1 的 `mathInline` / `mathBlock` 原子节点，没有第二套编辑器、没有覆盖在字段上的 `TextBox`、也没有 `WebView`。Phase 3 在这些节点里加入自己的结构光标和矩阵单元编辑：画布、命中测试与修改共享同一棵 AST，文档仍只保存公式原文。

实现分布在 [`src/controls/rich_edit_math.rs`](../../src/controls/rich_edit_math.rs)（模式插件与自动构建）、[`src/controls/rich_edit_math_edit.rs`](../../src/controls/rich_edit_math_edit.rs)（结构化编辑插件、命令、剪贴板与视图状态）和 [`src/controls/rich_edit_box.rs`](../../src/controls/rich_edit_box.rs)（公开入口）；[`src/math/editor`](../../src/math/editor/mod.rs) 是纯 AST 位置、几何、命中、导航与修改算法。格式读取与写出见[数学格式与转换](math-formats.md)，排版见[数学排版子系统](math-rendering.md)。

## 模式归属：会话，不是控件

`RichEditMathMode` 是 `NoMath`（默认）与 `MathOnly` 两个取值，`as_str` 为 `nomath` / `mathonly`，`parse_name` 另接受 `off` / `none` / `text` 与 `on` / `math`。模式是一个 NSH 插件（key `fluent-rich-edit-box-math-mode`），因此：

- 同一 `EditorSession` 上的两个视图读到同一个模式，不会各说各话；
- 控件重建 / 重挂载不会丢模式，也不会重复安装插件；
- `rich_edit_save_document` 的 JSON 里包含 `{"mode": "nomath" | "mathonly"}`，`rich_edit_restore_document` 随会话插件状态恢复；
- 每个会话各持一份，互不影响：两个会话可以一个 `NoMath`、一个 `MathOnly`。

| 模式 | 行为 |
| --- | --- |
| `NoMath` | 普通富文本：输入、格式、粘贴、输入法、撤销都按 NSH 原生行为；键入的 `1/2` 不会被理解成公式；已有公式节点照常显示、选中、删除、替换；Phase 1 的显式公式入口仍可用。 |
| `MathOnly` | 在 `NoMath` 全部能力之上，把**完整**的线性 UnicodeMath 表达式在边界处转成公式节点；`1/2`、`4^2`、`x_1`、`(a+b)/(c+d)`、`∑_(i=1)^n i` 等都会排版；富文本、格式、输入法、撤销照旧。点击公式进入结构光标后，内部输入与命令由 Phase 3 插件先处理；未进入公式时保留原来的自动构建规则。 |

关闭模式后不再有自动理解，也没有「输入成本」：模式插件只在 `handle_text_input` / `handle_paste` 里做一次模式判断后返回，不做扫描、不建会话、不改文档。显式插入和结构化编辑是独立入口，在 `NoMath` 中也可用。

`starter_plugins()` 会用[排版替换关闭版](../../src/controls/rich_edit_math.rs)的 starter 插件：`1/2 → ½`、`^2 → ²`、`^3 → ³`、`*` 两侧数字、`+/-`、`!=`、`<-`、`->` 都被关掉。WinUI 的 `RichEditBox` 本来就不做这些替换，而它们会在数学模式看到字符之前吃掉 `1/2`、`^2` 等输入；引号、破折号、省略号等其余替换保留。

## 切换模式

`rich_edit_set_math_mode(editor, mode) -> bool` 返回是否真的切换。规则按 WinUI 的 `ITextDocument.SetMathMode`：**一次真正的切换会重建一个空文档**——内容、撤销 / 重做历史与选区一起清掉，模式更新，返回 `true`。公开文档在这里明确写：切换模式会清空内容。

| 情形 | 结果 |
| --- | --- |
| 设置与当前相同的模式 | `false`，文档、选区、历史、模式都不变 |
| `NoMath → MathOnly` / `MathOnly → NoMath` | 清空文档、选区与撤销 / 重做历史，模式更新，返回 `true` |
| 重渲染、主题 / 外观变化、控件重建、恢复文档 | 不是切换，不动内容 |
| 两个视图共享一个会话 | 一个视图切换后另一个立即读到新模式与新（空）文档 |

实现用 `EditorState::create` 以同一 schema 与带新模式的插件列表新建一个空文本文档，再 `update_state`；不是 `set_text("")` 循环，也不触发重复通知。同一模式下重复调用直接返回，所以「重新渲染 → 输入框被清空」这类误清不会发生；这是对官方「每次调用都清空」的收紧，偏差记在 [RichEditBox 规范](../controls/rich-edit-box.md)里。

## 自动构建：何时把线性文本变成公式

**不是每敲一个字符都转换**：`1/2` 在第二个字符后若立刻成为原子节点，`1/23` 的 `23` 就再也进不了分母。构建发生在边界：

| 触发 | 说明 |
| --- | --- |
| 在表达式后键入**空格** | `1/2` 后空格 → 分母 `2` 定稿并排版；空格本身作为公式后的普通文本保留 |
| 粘贴公式 | 单行文本；以 `<` 开头按 MathML 读，否则按 UnicodeMath 读；必须能构建成结构 |
| 显式 setter | `rich_edit_set_mathml`、`rich_edit_set_unicode_math` |

**不是触发**：段落回车、Tab、光标移开、失焦、每输入一个字符。未完成的 `1/`、`x^`、`x_`、`√(`、`(a+b`、`\fra` 都留在文档里，不报错、不清空、不塞错误节点、不打断继续输入或退格。可构建的判定基于解析结果：数字、单个标识符、`a+b`、普通单词保持文本；分数、根式、角标、重音、定界组、矩阵、大运算符上下限等结构化节点才生成公式。

构建过程只有**一次** transaction：从光标向前收集连续的线性字符（ASCII 字母数字与 `+ - * / ^ _ ( ) [ ] { } . , ! ' & | < > = : ; \`，以及任何非空白、非控制、非 `U+FFFC` / 零宽空格的 Unicode 字符；所在块不能是代码块），`ast_from_unicode_math` 解析，替换这段文本为公式节点（节点 `source` 保留键入的原文、`syntax` 为 `unicodemath`），在公式后补上触发的空格，光标落其后，`TransactionOrigin::Input`，`scroll_into_view`，再 `close_history` 让转换成为**独立历史事件**。

撤销因此可验证：

```text
键入 1/2      → 文档 "1/2"（一次输入历史）
键入空格      → 文档 "$1/2$ "（构建是第二次历史事件）
撤销          → 回到线性 "1/2"（空格随构建事件一起撤掉，不再有停顿）
再撤销        → 空文档（输入事件）
重做两次      → "1/2"，再 "$1/2$ "
```

不会出现「撤销一次就吞掉整段输入」或「一次转换堆出好几步」；测试 `a_built_formula_undoes_to_its_linear_text_and_redoes` 与探针都跑这条链。

### 回到线性编辑

尚未进入结构化编辑时，选中一枚公式后键入字符：插件在 `handle_text_input` 的 `from != to` 分支把整枚公式换回它的 UnicodeMath 线性源码并追加该字符，光标停在末尾，一次 transaction、一个撤销步骤。于是「点中公式 → 输入 `+1`」= 进入线性编辑，不丢结构；`rich_edit_set_unicode_math` / `rich_edit_set_mathml` 则给调用方按钮用的显式替换。

### 输入法、粘贴与死循环

- **输入法**：组合中的文本只存在于 NSH 视图的 sink，文档只收到提交后的 `text_input`；插件看不到半成品 CJK 串，所以不转换、不重建会话、不销毁节点、不挪光标，提交后该构建才构建；`NoMath` 的输入法路径完全没变。
- **粘贴**：走 `handle_paste`；纯文本单行且能构建时才换成行内公式节点（`display` 定为 `Inline`），其余照常插入文本；替换是独立历史事件。
- **无死循环**：构建 transaction 不是 appended transaction，插件只在自己的 `handle_text_input` 里 dispatch 一次；不会「每次变更回调再转换」。

## 结构化编辑：公式内部的光标

`fluent_rich_edit_box` 安装的 `MathNodeView` 把公式画布上的字形、分数线、根号、角标与矩阵单元做成真实命中区域。点击分数分子 / 分母、根号被开方体、根指数、上下标、大型运算符的上下限或矩阵单元后，会话进入结构编辑；`rich_edit_is_editing_math` 报告是否仍有有效内部光标，`rich_edit_math_caret` 返回公式的文档起点与该公式内的 `(anchor, head)`，`rich_edit_math_wake` 提供随内部光标或选区变化而递增的响应式信号。`rich_edit_leave_math` 只离开内部编辑，不删除公式。

内部位置是 `MathPosition`：从根到槽的子节点 / 结构角色路径加槽内 UTF-16 偏移，最多 64 层；不是文档字节位置。`MathSelection` 是同一棵 AST 内的两个位置；`MathGeometry::of(&expression, font_size)` 公开命中、槽矩形、插入点与选区矩形。`MathMove`、`MathCaretStop`、`MathSlotGeometry` 与 `crate::math::editor` 的导航 / 插入 / 删除 / 矩阵函数都是纯操作，可单测而不必启动窗口。内部状态保存在会话的编辑插件里，不进入节点属性、保存 JSON 或渲染缓存。

| 输入或命令 | 行为 |
| --- | --- |
| 可打印文本、`MathCommand::Typed(char)` | 在内部选区写入一个字符；一次修改是一个 `Input` transaction，并关闭输入合并，撤销一次退回上一步。 |
| 方向键、`Home` / `End`、`Tab` / `Shift+Tab` | 在槽内、竖直结构或上下一个槽移动；`Shift` 加左右键扩展内部选区。左右到公式外围后离开到正文前 / 后，`Enter` 放到公式后，`Escape` 逐层退出，`Backspace` 在起点无内容可删时退出。没有可移动目标的导航键交还宿主；删除与剪贴板键的消费规则见下。 |
| `Backspace` / `Delete` | 结构光标有效时由本控件消费，包括 `Ctrl` 等修饰键变体。有内部目标就删除内部选区或相邻字符 / 结构；没有可删目标的 `Delete` / `Ctrl+Delete` 是无操作并被消费，不会让宿主删掉整枚公式。折叠的 `Backspace` 在根起点退出正文；`Backspace` 删去分子最后一个字符仍保留分数与内部光标，不会把整枚公式换成源码。 |
| `Ctrl` / `Cmd` + `A`、`C`、`X` | 结构光标有效时这些快捷键均被消费。A 选整枚公式的内部内容；C 仅在内部选区非空时把片段写成 `$…$` 的 LaTeX 文本和 HTML `<code>` 片段；X 仅在复制成功后删除该内部选区。折叠选区的 C / X 是无操作，保留公式、内部位置与原剪贴板，不会让宿主复制或剪切整枚公式。除上述删除键外，其他修饰键组合交还宿主。 |
| 公式粘贴 | 内部光标有效时接管单行非空文本：`$…$` / `$$…$$` 按 LaTeX，`<` 开头按 MathML，其余按 UnicodeMath。解析后插入内部选区；UnicodeMath 读不出时按文本插入，LaTeX / MathML 失败或空白 / 多行交给宿主。 |
| `MathCommand::Structure` / `Wrap` | 在当前槽插入或把内部选区包为分数、根式、上下标、矩阵、大型运算符、定界符等；`Wrap` 包住光标前的原子，如 `x` 后上标得到 `x^{□}`。 |
| `AddMatrixRow` / `AddMatrixColumn` / `DeleteMatrixRow` / `DeleteMatrixColumn` | 在光标所在的矩阵内增加行或列，或删去光标所在的行 / 列；不允许删掉唯一的行或列。 |
| `ReleaseStructure`（库扩展） | 把同一公式重写为 UnicodeMath 并更改保存的 `syntax`，AST 结构不变；撤销连同原 LaTeX 输入格式恢复。 |

`rich_edit_math_command(editor, command)` 执行与键盘相同的内部提交，`rich_edit_math_source(editor)` 返回当前公式的原始 `(source, syntax)`。每次内部修改在焦点节点的范围内做普通 transaction：替换为按新 AST 重新排版和规范写出的公式节点，规范化为新几何中的光标，`scroll_into_view`，再以 `Input` 来源提交。它仍走共享 `EditorSession` 的历史与重做，不是独立的文档。键入 / 删除保留节点原有 `syntax` 并写回该格式的规范源；只有显式 `ReleaseStructure` 改格式。未编辑时保存与恢复保留原始输入、`syntax`、`display` 和模式。

`MathNodeView` 核对旧光标仍指向当前选区的同一个节点；外部替换、模式切换或文档恢复使旧光标失效，下一次点击按新几何重建。`readonly` 与 `disabled` 拒绝进入和改写。内部几何支持分数、根式、脚本、大型运算符上下限与矩阵等有槽结构；它是本库自有的 AST 编辑器，不是 WinUI 的编辑栈，不读取 / 写出 MathML 的可编辑树，也没有完整 UnicodeMath 的矩阵布局语义。剪贴板是公式片段文本，不带 AST；输入法组合只以宿主提交的文本回调为边界，原生探针未自动化真实组合窗口。完整按键、命令、可访问性和限制见 [RichEditBox 规范](../controls/rich-edit-box.md#结构化编辑在公式内部放置真实光标)。
## 当前公式、`SetMathML` 与 `GetMathML`

「当前公式」的判定顺序对读取与写入一致：

1. 选区正好覆盖一整枚公式节点；
2. 否则**空选区**（真正的光标）在公式内，或**正好贴着**公式的某一侧（位置等于公式起点或终点；只是在同一段文本里靠近不算）；
3. 否则整篇文档只有一枚公式。

非空选区只要不是一整枚公式，就**不会**走到第 2 步：选区覆盖的正文本来就要被替换，若按选区起点再判一次邻接，`$x$abcdef` 里选中 `abc` 再写入就会把未选中的 `$x$` 一起覆盖（会得到 `$y^2$abcdef`，而正确结果是 `$x$$y^2$def`）。

都不满足时没有单一当前公式。`rich_edit_set_mathml` 在这个情形下按 WinUI 的行为**插入**到光标处；`rich_edit_get_mathml` 返回空字符串——这就是官方对「多行公式」的返回值：多段落、多枚公式或没有公式都算「没有单一当前公式」，与视觉换行无关；改窗口宽度不改变内容，也不改变这个判定。

| 入口 | 模式要求 | 语义 |
| --- | --- | --- |
| `rich_edit_get_mathml(&EditorSession) -> Result<String, MathError>` | 必须 `MathOnly`，否则 `MathError::ModeOff`（对应 WinUI 的 `E_INVALIDARG`） | 当前公式的 MathML 3；不建 transaction、不改选区 / 焦点 / 历史 / 回调；没有单一当前公式时为 `""` |
| `rich_edit_set_mathml(&EditorSession, &str) -> Result<bool, MathError>` | 同上 | 先 `read_math_input` 与 `check_layout`，再在**一次** transaction 里替换当前公式或插入；连续调用是替换不是追加；失败时文档、选区与历史保持原样（官方会清空文档，本库偏差在此） |
| `rich_edit_set_unicode_math(&EditorSession, &str)` | 两种模式都可（显式 setter，是库扩展） | 校验并排版后写入节点，节点 `source` 保留给定线性原文 |
| `rich_edit_get_unicode_math` / `rich_edit_get_latex` | 无（库扩展） | 当前公式的线性写法 / 规范 LaTeX；没有单一当前公式时 `""` |
| `rich_edit_insert_math_input` / `rich_edit_replace_math_input` | 无 | 解析 `MathInputSyntax`（LaTeX / UnicodeMath / MathML）、检查排版、再插入或替换；失败返回 `MathError`，不动文档 |
| `rich_edit_math_in_syntax` / `rich_edit_math_mathml` / `rich_edit_math_linear` | 无 | 选区正好是一枚公式时按指定语法写出，否则 `None` |

「贴着一侧」是逐子节点累加偏移后比较的，不是「看相邻子节点序号」：`$x$abcdef` 把光标放在 `c` 与 `d` 之间，既不在公式里也不贴着公式，写入会插入到光标处而不是替换 `$x$`。

写入后的选区沿用 Phase 1 的映射规则：行内公式留下插入点，块级公式整枚选中，跨类型替换也不复用旧位置。块级公式在重新线性编辑时会先转成段落，转换本身多出一个开头位置，插入点要把它算进去，否则连续键入的字符会反过来（`ab` 变成 `ba`）。错误类型见 `MathError`：`Empty`、`TooLong`、`Syntax`、`Layout`、`Unsupported`、`TooComplex`、`ModeOff`；`message()` 给出可读文本，调用方可以原样展示。

**偏差要与官方行为对照阅读**：WinUI 的 `SetMathML` 在格式错误时清空文档，本库保留文档并返回错误（任务要求的「失败不破坏文档」）；WinUI 对同一模式重复调用 `SetMathMode` 也清空，本库视为无操作（避免渲染 / 主题变化误清）；WinUI 的 `GetMathML` 多行返回空串，本库定义为「没有单一当前公式」——多段落、多公式、无公式都返回空串，而不是按视觉行数判断。

## 持久化

| 数据 | 存法 |
| --- | --- |
| 公式 | `mathInline` / `mathBlock` 节点：`source`（原文）、`syntax`（`latex` / `unicodemath` / `mathml`）、`display`、`version` = 1 |
| 模式 | 会话插件状态 `{"mode": …}`，随 `rich_edit_save_document` 的 JSON 一起保存 |
| 未完成的线性表达式 | 就是普通文本，保存 / 恢复原样保留，恢复后可以继续输入 |
| 渲染结果 | 不保存：`Painter`、`DisplayList`、SVG、PNG、布局路径都不是文档数据 |
| 结构光标与内部选区 | 会话视图状态，不写入 JSON 或节点属性；外部替换、恢复或模式切换后旧光标失效，点击当前几何重建 |

Phase 1 文档（只有 `source`、缺 `syntax`）按 LaTeX 读取，照常可编辑可排版。未知的更高 `version` 不会被猜着解释：节点仍按 `source` 读取并在排版失败时显示源码文本，不崩溃。恢复一个 `MathOnly` 文档不会「先恢复再被模式切换清空」：`rich_edit_restore_document` 直接以保存的插件状态更新会话，不调用 `set_math_mode`，因此不是切换。超过 `MAX_EXPRESSION_LEN`（4 096 字节）的 MathML 只保存它读出的规范 LaTeX，这是节点属性预算下的有损点，已在格式文档里声明。

## 主题、颜色与只读

公式颜色来自画布继承的文字色，除非公式带显式 `mathcolor`（AST 的 `Style.color`）。因此：亮 / 暗 / 高对比度预览切换只重绘，不重排、不产生撤销记录；选中公式时用选区底色与高对比文字色反色；`readonly` 与 `disabled` 沿用字段状态，不能输入、不能插入或删除公式；作者显式写的黑色在暗主题仍是黑色（与 WinUI 一致：显式颜色不是主题令牌），需要随主题的公式不要写 `mathcolor`。

## 性能与资源

在开发机（Windows 11 x64、150% DPI、release）用临时 crate 内测例测得；数字是可复核的量级，不是承诺：

| 操作 | 时间 / 规模 |
| --- | --- |
| 首次排版 `x^2+y^2=z^2`（冷） | 1.38 ms（含一次性字体解码 1.77 ms 在进程首次） |
| 二次排版同一公式（命中缓存） | 0.031 ms |
| 二次方程 `\frac{-b \pm \sqrt{b^2-4ac}}{2a}` 冷 | 0.253 ms |
| 10×10 矩阵冷 / 缓存命中 | 3.77 ms / 2.67 ms（几何克隆占主，见排版文档） |
| 10 / 100 条不同公式 | 0.94 ms / 10.9 ms |
| 键入 `1/2 `（含构建） | 0.150 ms |
| 连续键入 17 个字符（无构建） | 0.472 ms / 串，约 0.028 ms / 字符 |
| `rich_edit_set_unicode_math` 替换 | 0.049 ms |
| `rich_edit_get_mathml` | 0.018 ms |
| LaTeX → MathML / MathML → LaTeX | 0.050 ms / 0.025 ms |
| 200 次模式切换 | 0.008 ms / 次（每次重建空文档，不重排） |
| 字号扫 41 档 × 400 次 | 0.015 ms / 次，布局缓存 1 项、绘制缓存 40 项 |
| 保存 / 恢复文档 | 0.008 ms / 0.022 ms（`$1/2$` 文档 JSON 296 字节） |

缓存是线程内 LRU，容量 128，键包含 `source`、`syntax`、`display`（绘制另含字号）；错误不进缓存；转换本身不缓存派生 LaTeX 到节点，所以「改了原文再导出」不会拿到旧缓存。setter 在写入前调用 `typeset`，排版失败不会把公式换成错误文本。

资源上限：MathML 1 MiB / 20 000 元素 / 嵌套 256 层；UnicodeMath 8 KiB；AST 4 096 节点、64 层；表达式源码 4 096 字节；布局边长 100 000 DIP。超过即报错，文档不变。

## 样例与探针

- 画廊样张：`cargo run -p fluent-nsh-showcase --bin rich_edit_math_editor -- --light`（也接受 `--dark` 等外观参数）展示七个区块：基础分数与根式、嵌套分数与根式、大型运算符和极限、矩阵、混排正文、实时格式读数、结构命令工具栏。工具栏可插入结构、包裹、增删行列、撤销 / 重做、清理、保存 / 恢复与 ReleaseStructure；每个区块都有说明文字，按钮调用真实 API。
- 原有模式与转换画廊：`cargo run -p fluent-nsh-showcase --bin rich_edit_math -- --light` 保留 Math Mode、Working with MathML、格式转换和模式切换四块；`--probe` 则换成供既有 `smoke_rich_edit_math.py` 驱动的固定夹具（Math 输入、MathML 区、四种形状、模式区、只读 / 禁用与共享视图）。
- 结构编辑样张：`rich_edit_math_editor --probe` 把同一可执行文件换成固定夹具，含分数、根号、矩阵、结构命令、混排正文、只读 / 禁用、模式与 MathML 转换控件；UIA 不暴露逐个公式槽的无障碍元素，内部光标位置由样张以文本报告供探针读取。
- 公式样张 `cargo run -p fluent-nsh-showcase --bin math_block` 与普通 RichEditBox 样张 `cargo run -p fluent-nsh-showcase --bin rich_edit_box` 都保留。
- 结构编辑探针：`python scripts/windows/smoke_rich_edit_math_editor.py`（默认 `target/debug/rich_edit_math_editor.exe`，`--exe` / `--out` 可改；截图与结果写到 `target/rich-edit-math-editor-probe`）。它投递窗口消息、UIA 与 `PrintWindow`，不移动系统鼠标 / 键盘；组合键通过 `AttachThreadInput` 在目标 UI 线程临时设置键盘状态后投递 `WM_KEYDOWN` 并恢复，真实剪贴板用例只在原剪贴板为空时运行：同一 `OpenClipboard` 锁内确认空后才写入哨兵，清理前核对剪贴板序列号与文本仍属于测试；非空或忙碌时报告跳过，不清空、不覆盖图片 / 文件 / 富文本 / 私有格式。`test_smoke_rich_edit_math_editor.py` 另在子进程的新窗口站与桌面中验证私有空剪贴板的写入、拒绝覆盖、过期所有权清理及再次写入。验证分子 / 分母命中与字符插入、嵌套分数和根指数、上下移动、Backspace、工具栏上标和矩阵单元 Tab 输入、增删行列几何、ReleaseStructure 与撤销恢复 LaTeX、保存 / 恢复编辑后的 UnicodeMath、只读 / 禁用拒绝、MathOnly 切换清空、混排正文退出与重入、SetMathML 使旧光标失效以及编辑后撤销。P1 回归在 `a+b` 根行末核对 Delete / Ctrl+Delete 为无操作且后续键入得 `a+bc`，在分数分子折叠光标核对 C / X 不改公式 / 哨兵剪贴板 / 内部位置，`Shift+Right` 非空选区的 C 则写入 `$a$` 且不改公式。

## 验证

- 单元测试（`cargo test --workspace --locked`）：库 327 项（第二阶段提交时为 242 项，其两轮审核修复共补 13 项回归；第三阶段新增 70 项，本轮 P1 键盘所有权修复再补 2 项），其中公式相关覆盖模式往返命名、切换清空内容与历史、同模式无操作、保存 / 恢复模式、两会话独立、空格构建与 `1/23` 分母增长、未完成表达式保留、普通词与 `a+b` 不构建、`NoMath` 不解释、撤销 / 重做链、覆盖公式回到线性、CJK 不误判、`SetMathML` 替换而非追加、原文格式保留、无公式时 `GetMathML` 为空、坏 MathML 保持文档 / 选区 / 历史、线性 setter 拒绝坏输入，以及三种格式的往返与 MathML 深度 / 长度限制；第三阶段还覆盖结构编辑的 AST 位置 / 几何 / 命中、导航与选区、键入 / 删除 / 命令、撤销 / 重做与光标恢复、只读 / 禁用 / 模式失效、原文格式保留与 ReleaseStructure、保存 / 恢复和内部剪贴板。本轮两条回归覆盖根行末 Delete / Ctrl+Delete 的无操作消费，以及分子折叠光标的 C / X 保留公式、剪贴板与位置。
- 原生探针：`smoke_rich_edit_math.py` 与 `smoke_rich_edit_math_editor.py` 退出 0；数据与截图见 `target/rich-edit-math-probe`、`target/rich-edit-math-editor-probe`；模式 / 转换见[第二阶段 Windows 验证记录](../validation-windows.md#richeditboxmath)，结构编辑见[第三阶段 Windows 验证记录](../validation-windows.md#richeditboxmath-phase3)。既有 `smoke_rich_edit_box.py`、`smoke_math_block.py` 也重新确认普通富文本与 MathBlock 未回归。
- 未自动化 / 未验证：真实 WinUI 逐帧对照、真实 Cambria Math 字形与度量对照、系统高对比度主题（只用库内预览调色板）、macOS、真实输入法组合窗口、屏幕阅读器朗读公式、触控。
