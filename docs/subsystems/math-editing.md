# 数学编辑子系统

WinUI 的 `RichEditBox` 有 `RichEditMathMode`：默认 `NoMath` 是普通富文本，`MathOnly` 把键入的线性 UnicodeMath 读成公式。本库把同一套模式、自动构建与 MathML 读写加到共享 `EditorSession` 上，文档模型仍是 Phase 1 的 `mathInline` / `mathBlock` 原子节点，没有第二套编辑器、没有覆盖在字段上的 `TextBox`、也没有 `WebView`。

实现分布在 [`src/controls/rich_edit_math.rs`](../../src/controls/rich_edit_math.rs)（模式插件与自动构建）和 [`src/controls/rich_edit_box.rs`](../../src/controls/rich_edit_box.rs)（公开入口）；格式读取与写出见[数学格式与转换](math-formats.md)，排版见[数学排版子系统](math-rendering.md)。

## 模式归属：会话，不是控件

`RichEditMathMode` 是 `NoMath`（默认）与 `MathOnly` 两个取值，`as_str` 为 `nomath` / `mathonly`，`parse_name` 另接受 `off` / `none` / `text` 与 `on` / `math`。模式是一个 NSH 插件（key `fluent-rich-edit-box-math-mode`），因此：

- 同一 `EditorSession` 上的两个视图读到同一个模式，不会各说各话；
- 控件重建 / 重挂载不会丢模式，也不会重复安装插件；
- `rich_edit_save_document` 的 JSON 里包含 `{"mode": "nomath" | "mathonly"}`，`rich_edit_restore_document` 随会话插件状态恢复；
- 每个会话各持一份，互不影响：两个会话可以一个 `NoMath`、一个 `MathOnly`。

| 模式 | 行为 |
| --- | --- |
| `NoMath` | 普通富文本：输入、格式、粘贴、输入法、撤销都按 NSH 原生行为；键入的 `1/2` 不会被理解成公式；已有公式节点照常显示、选中、删除、替换；Phase 1 的显式公式入口仍可用。 |
| `MathOnly` | 在 `NoMath` 全部能力之上，把**完整**的线性 UnicodeMath 表达式在边界处转成公式节点；`1/2`、`4^2`、`x_1`、`(a+b)/(c+d)`、`∑_(i=1)^n i` 等都会排版；富文本、格式、输入法、撤销照旧。 |

关闭模式后不再有自动理解，也没有「输入成本」：插件只在 `handle_text_input` / `handle_paste` 里做一次模式判断后返回，不做扫描、不建会话、不改文档。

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

选中一枚公式后键入字符：插件在 `handle_text_input` 的 `from != to` 分支把整枚公式换回它的 UnicodeMath 线性源码并追加该字符，光标停在末尾，一次 transaction、一个撤销步骤。于是「点中公式 → 输入 `+1`」= 进入线性编辑，不丢结构；`rich_edit_set_unicode_math` / `rich_edit_set_mathml` 则给调用方按钮用的显式替换。

### 输入法、粘贴与死循环

- **输入法**：组合中的文本只存在于 NSH 视图的 sink，文档只收到提交后的 `text_input`；插件看不到半成品 CJK 串，所以不转换、不重建会话、不销毁节点、不挪光标，提交后该构建才构建；`NoMath` 的输入法路径完全没变。
- **粘贴**：走 `handle_paste`；纯文本单行且能构建时才换成行内公式节点（`display` 定为 `Inline`），其余照常插入文本；替换是独立历史事件。
- **无死循环**：构建 transaction 不是 appended transaction，插件只在自己的 `handle_text_input` 里 dispatch 一次；不会「每次变更回调再转换」。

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

- 画廊：`cargo run -p fluent-nsh-showcase --bin rich_edit_math -- --light`（也接受 `--dark` 等外观参数）展示四个区块：Math Mode（官方 MathMode 用例的复刻，实时状态显示文本 / MathML 有无）、Working with MathML（`Set MathML`、`Clear formula` 与实时 MathML 代码，使用 Gallery 自己的样本字符串，暗色时把 `mathcolor` 换成 `#FFFFFF`）、格式转换（LaTeX / UnicodeMath / MathML 输入与三路输出、复制、错误提示）、模式切换（NoMath / MathOnly、内容、选区、撤销 / 重做、保存 / 恢复，并注明切换会清空内容）。所有按钮都调用真实 API。
- 探针页：`--probe` 把同一可执行文件换成固定夹具（Math 输入、MathML 区、四种形状、模式区、只读 / 禁用与共享视图），由原生探针驱动窗口消息与 UIA。
- 公式样张 `cargo run -p fluent-nsh-showcase --bin math_block` 与普通 RichEditBox 样张 `cargo run -p fluent-nsh-showcase --bin rich_edit_box` 都保留。
- 探针：`python scripts/windows/smoke_rich_edit_math.py`（默认 `target/debug/rich_edit_math.exe`，可用 `--exe` / `--out`）。它验证启动、默认 `NoMath`、真实逐字输入与空格构建、`1/23` 不被提前锁死、`1/` 与 `x^` 留在文本、MathML 设置 / 读取 / 清除 / 重复替换不追加、撤销 / 重做链、模式切换清空与历史清空、同模式保留、保存 / 恢复、只读 / 禁用拒绝输入，以及四种外观下分数 / 上下标 / 根号 / 矩阵的**结构像素**（分子与分母在横线两侧、上标高于基线、根号覆盖被开方式、矩阵行列可数），暗色下公式可读、高对比度可读、减少动效与亮色逐像素一致。它不移动系统鼠标 / 键盘、不改剪贴板、不打扰其他程序。

## 验证

- 单元测试（`cargo test --workspace --locked`）：库 255 项（第二阶段提交时为 242 项，两轮审核修复各补了 11 项与 2 项回归），其中公式相关覆盖模式往返命名、切换清空内容与历史、同模式无操作、保存 / 恢复模式、两会话独立、空格构建与 `1/23` 分母增长、未完成表达式保留、普通词与 `a+b` 不构建、`NoMath` 不解释、撤销 / 重做链、覆盖公式回到线性、CJK 不误判、`SetMathML` 替换而非追加、原文格式保留、无公式时 `GetMathML` 为空、坏 MathML 保持文档 / 选区 / 历史、线性 setter 拒绝坏输入，以及三种格式的往返与 MathML 深度 / 长度限制。
- 原生探针：`smoke_rich_edit_math.py` 退出 0；数据与截图见 `target/rich-edit-math-probe` 与[最终 Windows 验证记录](../validation-windows.md#richeditboxmath)。Phase 1 的 `smoke_rich_edit_box.py`、`smoke_math_block.py` 仍退出 0，确认普通富文本与 MathBlock 未回归。
- 未自动化 / 未验证：真实 WinUI 逐帧对照、真实 Cambria Math 字形与度量对照、系统高对比度主题（只用库内预览调色板）、macOS、真实输入法组合窗口、屏幕阅读器朗读公式、触控。
