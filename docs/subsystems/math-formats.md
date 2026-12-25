# 数学格式与转换

同一枚公式在本库里只有一份结构：`MathExpression { source, syntax, display }` 是文档节点保存的原文，`crate::math` 的 `MathNode` 是解析后的语义树。LaTeX、UnicodeMath 与 MathML 3 Presentation 是这棵树的三种写法；`Painter`、`DisplayList` 与任何渲染像素都不参与保存或转换。排版引擎仍只有 RaTeX（见[数学排版子系统](math-rendering.md)），非 LaTeX 输入先经 `resolved()` 转成 LaTeX 再排版。

| 模块 | 职责 |
| --- | --- |
| [`src/math/ast.rs`](../../src/math/ast.rs) | `MathNode` 语义树 ... |
| [`src/math/latex.rs`](../../src/math/latex.rs) | `ast_from_latex(source)` / `latex_from_ast(&node)`，经 `ratex_parser` 读取 |
| [`src/math/unicode_math.rs`](../../src/math/unicode_math.rs) | `ast_from_unicode_math(source)` / `unicode_math_from_ast(&node)` |
| [`src/math/mathml.rs`](../../src/math/mathml.rs) | `ast_from_mathml(source) -> MathMlDocument { node, display }` / `mathml_from_ast(&node, display)` |
| [`src/math/convert.rs`](../../src/math/convert.rs) | `MathInputSyntax`、`MathInput { ast, latex, display }`、`read_math_input(source, syntax)`、`write_math_input(&node, syntax, display)` |
| [`src/math/expression.rs`](../../src/math/expression.rs) | `MathExpression`、`MathSyntax`、`MathDisplayMode`、`resolved()` |

## 唯一权威与一致性

- `MathExpression::source` 是调用方写下的原文：LaTeX、UnicodeMath 或 MathML；`syntax` 记录它属于哪一种；`display` 记录行内 / 块级。三者一起存入节点属性，保存 / 恢复不会退化成只能重排出的 LaTeX。
- 文档节点仍是 Phase 1 的 `mathInline` / `mathBlock`，`version` 仍是 1，没有新字段：`syntax` 取 `latex`（默认，缺省也按它读）、`unicodemath`、`mathml`；`source` 保存原文。Phase 1 只写 `source` 的文档照旧加载，LaTeX 仍可编辑。
- `resolved()` 返回可排版的 LaTeX 视图：LaTeX 直接克隆；UnicodeMath / MathML 经 `read_math_input` 解析后转成 `MathExpression::new(latex)`，沿用调用方的 display。它不写回节点，所以转换不是文档变更，也不会用派生 LaTeX 覆盖原文。`latex_source()` 是对外的同一条派生路径。
- 读取与写出双向都是纯函数；每次写出的结果都先经 `latex::bound` 或长度检查再返回。
- 排版与渲染缓存的键是 `(source, syntax, display)`（渲染另加字号位模式），三种语法同串不会碰撞；改主题不重排。

```rust,ignore
use fluent_nsh::math::{
    MathInputSyntax, MathNode, ast_from_mathml, ast_from_unicode_math,
    mathml_from_ast, read_math_input, write_math_input,
};

// 任一语法 → 语义树
let input = read_math_input("(a+b)/(c+d)", MathInputSyntax::UnicodeMath)?;
// input.ast 是共享结构，input.latex 是可排版的 TeX，input.display 来自 MathML 文档（其余为 Inline）
let mathml = write_math_input(&input.ast, MathInputSyntax::MathMl, input.display)?;
let back = ast_from_mathml(&mathml)?; // back.node == input.ast
assert_eq!(back.node, input.ast);
```

## 三种写作方式

| `MathInputSyntax` / `MathSyntax` | `as_str` | 读入 | 写出 |
| --- | --- | --- | --- |
| `Latex`（默认） | `latex` | `ast_from_latex`（RaTeX 解析器） | `latex_from_ast` |
| `UnicodeMath` | `unicodemath` | `ast_from_unicode_math`：本库的线性子集 | `unicode_math_from_ast`：最小括号 |
| `MathMl` | `mathml` | `ast_from_mathml`：roxmltree 0.21 解析的 Presentation MathML | `mathml_from_ast` |

`parse_name` 另有别名：`tex` / `LaTeX`，`unicode-math` / `linear` / `utn28`，`mathml3`。`MathExpression` 的构造器 `new(source)`（LaTeX）、`.unicode_math(source)`、`.mathml(source)` 与 `.syntax(…)`、`.display_mode(…)` 是 Phase 1 构造器的扩展；返回错误的入口把失败折成 `MathError`，不会注入错误节点代替公式。

## LaTeX 支持范围

LaTeX 是 Phase 1 起一直使用的内部写法，读取由 RaTeX 0.1.16 解析器完成、写出由 `latex_from_ast` 完成。已核对可往返的构造：

- 数字、单个拉丁 / 希腊字母（`\alpha \beta \gamma \delta \theta \lambda \mu \pi \sigma \varphi \omega \infty` 等）、二元与关系运算符（`+ - = < > \le \ge \ne \approx \in \notin \cup \cap \pm \mp \times \div \to \Rightarrow` 等）。
- 分式 `\frac{…}{…}`（含嵌套）、`\sqrt{…}`、`\sqrt[n]{…}`、上标 / 下标 / 上下标并列。
- `\sum` `\prod` `\int` 等大运算符的上下限（`\limits` 与非 limits 排法由 AST 的 `UnderOver` / `Scripts` 区分）、`\lim_{…}` 与 31 个常见函数名（`\sin \cos \tan \log \ln \exp \max \min \det \gcd` 等）。
- 括号等定界符、`pmatrix` `bmatrix` `Bmatrix` `vmatrix` `Vmatrix` `cases` `dcases` 环境及 `matrix` 的行列。
- 文本 `\text{…}`、空白 `\, \; \quad \qquad` 等、重音符（`\hat \tilde \bar \vec \dot \ddot \widehat` 等 19 种）、字体变体（`\mathbf \mathit \mathbb \mathcal \mathfrak \mathsf \mathtt \boldsymbol` 等 12 种）与 `\color{#RRGGBB}{…}`。
- 显式颜色只在 `#rgb` / `#rrggbb` / 命名色等 TeX 可读写法时直接写回，其他值保持转义、不会被当作 TeX 注入；排版器不认识的写法给出 `MathError`。

不支持的 LaTeX 构造（未知命令、未闭合参数、不支持的字体 / 环境等）返回 `MathError::Syntax` 或 `Unsupported`，原文保留、不做静默删改。

## UnicodeMath 线性子集

输入是 UTF-8 线性文本，空白只在需要分隔记号时有效；解析器按项（term）与序列递归下降，不做逐字符替换。已实现并有测试的范围：

| 写法 | 结构 |
| --- | --- |
| `2x+1`、`ab` | 相邻数字 / 字母 / 运算符按序成行，`ab` 是两个标识符不是乘积函数 |
| `1/2`、`(a+b)/(c+d)`、`1/(x+1)`、`a/(b/c)`、`x^2/3` | `/` 取**前一项**为分子、**后一项**为分母；带括号的操作数丢掉外层括号变成 `Delimited` / 分组，`1/23` 中 `23` 是完整的分母 |
| `x^2`、`x_1`、`x_1^2`、`x^(n+1)`、`x_(i+1)`、`x^(n+1)_(i+1)` | 角标参数是单个记号或括号组；上下标合并进同一 `Scripts` |
| `√(x+1)`、`√x`、`√(3&x)` | `Sqrt`；`&` 分隔的根指数结构为 nth root |
| `∑_(i=1)^n i`、`∏_(k=0)^(n-1) k`、`∫_0^1 x^2 dx` | 求和 / 连乘 / 积分及其上下限；`LIMIT_SYMBOLS` 上的角标合并进 `UnderOver` |
| `(a&b@c&d)` | 矩阵：`&` 分列、`@` 分行，外层括号给 `Matrix.open/close` |
| `\pi`、`\alpha`、`\frac{a}{b}`、`\sqrt{x}`、`\text{if }`、`\hat{x}` | 线性文本里的 TeX 风格转义命令（只接受已实现的命令） |
| `sin x`、`log x` 等 | 31 个命名函数名 |

共用的 Unicode 符号表覆盖任务要求的 `α β γ δ θ λ μ π σ φ ω ∞ ± × ÷ ≤ ≥ ≠ ≈ ∈ ∉ ∪ ∩ ∑ ∏ ∫ √ → ⇒`。超出子集的输入（未知命令、未闭合括号、`)` 后还有未读字符等）返回 `MathError::Unsupported` 或 `Syntax`，不吞掉内容。**不完整的表达式**（`1/`、`x^`、`x_`、`√(`、`(a+b`、`\fra`）不是错误节点：公共读取入口给出 `Empty` / `TooLong` / `Syntax` / `Unsupported` 错误，`RichEditBox` 的自动构建只接受完整结构，所以它们留在文档里仍是可继续键入的线性文本（见[数学编辑子系统](math-editing.md)）。

写出器 `unicode_math_from_ast` 输出最小括号的线性形式：数字、标识符与函数名作为分数参数可裸写，其他复合项加括号；角标与分数按优先级决定括号；项之间保留分隔空白（`∑_(i=1)^n i` 不会把尾随 `i` 吞进上标）。

## MathML 3 Presentation（XML）

读取用 `roxmltree` 0.21：`Document::parse_with_options(allow_dtd = false, nodes_limit = 20_000, entity_resolver = None)`，在解析前把有限集合的命名实体（如 `&InvisibleTimes;`、`&ApplyFunction;`）展开；外部实体、文件、网络与脚本一律不读。XML 声明、空白、换行、Unicode 符号与 UTF-8 都按 XML 规则处理；命名空间按 URI 判断——默认 `xmlns="http://www.w3.org/1998/Math/MathML"` 与自定义前缀（Gallery 用 `mml:`）都接受，不写死前缀；无命名空间的 `<math>` 也读。

| 元素 | 处理 |
| --- | --- |
| `math` | 根；`display="block"` → `Block`，其余 `Inline`；子元素组成主体 |
| `mrow` | 成行（相邻 `Row` 扁平合并） |
| `mi` `mn` `mo` `mtext` `ms` | 标识符 / 数字 / 运算符（纯空白变 `Space(0.25em)`）/ 文本；`mathvariant="normal"` 且内容为函数名时成为 `Function` |
| `mfrac` | 必须恰好两个子元素；`linethickness="0"` → `bar: false`；否则 `Syntax` |
| `msqrt` `mroot` | 平方根；`mroot` 恰两个子元素（先被开方式，后根指数） |
| `msub` `msup` `msubsup` `munder` `mover` `munderover` | 上下标与上下限；子元素个数必须正好是 2（`msubsup` / `munderover` 为 3），少一个或多一个都报 `Syntax`，不静默补空、不丢弃多余子节点；`accent="true"` / `accentunder="true"` 记为对应重音 |
| `mtable` `mtr` `mlabeledtr` `mtd` | 矩阵 / 表格的行与单元格；可按 `mtr` / `mtd` 隐式包裹 |
| `mfenced` | `open`（默认 `(`）`close`（默认 `)`）与子元素 → `Delimited`；`separators` 默认 `,`（缺省即 MathML 的默认）；列表按 MathML 3 逐个取用，**不足时重复最后一个**（不是取模循环，`separators="+-"` 的四个子元素是 `8+3-2-1` 而不是 `8+3-2+1`）；分隔符作为运算符子节点写入 body，因此 `(1,2)` 不会并成 `(12)` |
| `mstyle` `mpadded` `mphantom` `merror` | 样式 / 占位包裹层：保留子元素语义；`mstyle` 的 `mathvariant` `mathcolor` `mathbackground` 成为 `Style` |
| `semantics` | 取第一个非 `annotation` / `annotation-xml` 子元素；注释不进入结构 |
| `mspace` | `width` 的 em / px / % → `Space`（默认 0.25em） |
| `menclose` | 只接受 `notation="radical"` → `Sqrt`；`box` / `roundedbox` / `top` / `bottom` 保留子元素；其他 `notation` → `Unsupported` |
| `none` `mprescripts` | 空行 |
| 其他任何元素（含 Content MathML 元素、`annotation-xml` 的 HTML 内容、未知扩展） | `MathError::Unsupported`，报出元素名，不静默丢弃 |

读取的属性：`display`、`mathvariant`、`mathcolor`、`mathbackground`、`linethickness`、`accent`、`accentunder`、`open`、`close`、`width`、`notation`。**只容忍、不承载**的属性：`displaystyle`、`stretchy`、`fence`、`separator`、`scriptlevel`、`columnalign`、`rowalign`、`lquote`、`rquote`、`maxsize`、`minsize`、`symmetric`、`movablelimits`（不影响语义结构；写出时不再出现）。`mathcolor` / `mathbackground` 记为 `Style` 的显式字面颜色（规范化为 `#RRGGBB`），与继承主题前景（`None`）明确区分；因此作者指定黑色的公式在暗主题仍是黑色，未被指定颜色的公式随主题。

写出是紧凑 XML，总是带标准命名空间 `<math xmlns="http://www.w3.org/1998/Math/MathML" …>`：`display="block"` 只在块级时写出；`Style` → `mstyle` 的 `mathcolor` / `mathbackground` / `mathvariant`；XML 特殊字符 `& < > " '` 转义。例如 `\frac{a}{b}`、`x^2`、`\sqrt{x^2+y^2}` 分别写成 `mfrac`、`msup`、`msqrt`，嵌套分式保持嵌套 `mfrac`，`x_i^2` 是 `msubsup`，矩阵是 `mtable` 行 / 列。输出长度超过 `MAX_MATHML_LEN` 返回 `TooComplex`。

### 安全与资源上限

| 限制 | 值 | 失败类型 |
| --- | --- | --- |
| MathML 字节数（去首尾空白后） | `MAX_MATHML_LEN` = 1 048 576 | `TooLong { len, max }` |
| MathML 元素个数 | 20 000（roxmltree `nodes_limit`） | `Syntax`：解析器报节点超限 |
| XML 元素嵌套深度 | 256（`MAX_MATHML_DEPTH`；解析后、递归转换前迭代计算，超限 `TooComplex`） | `TooComplex` |
| UnicodeMath 字节数 | `MAX_UNICODE_MATH_LEN` = 8 192 | `TooLong` |
| 语义节点总数 / AST 深度 | `MAX_AST_NODES` = 4 096 / `MAX_AST_DEPTH` = 64 | `TooComplex` |
| LaTeX 源码长度 | `MAX_EXPRESSION_LEN` = 4 096；写 TeX 上限 `MAX_LATEX_LEN` = 65 536 | `TooLong` / `TooComplex` |
| 布局最大边长 | `MAX_PLACED_SIZE` = 100 000 DIP | `TooComplex` / `Layout` |

DTD、外部实体、`annotation-xml` 内的 HTML / 脚本、`<script>` 等一律不会被执行或读入；不支持的标签直接错误。错误文本 `MathError::message()` 可读，`Display` 打印同一条消息。变体：`Empty`、`TooLong { len, max }`、`Syntax(String)`、`Layout(String)`、`Unsupported(String)`、`TooComplex(String)`、`ModeOff`（仅 `RichEditBox` 的 math-only 入口使用）。

## 往返保证

结构相等按 `MathNode` 的 `PartialEq` 判定，不比较图片或像素。

- **LaTeX → AST → LaTeX**：`test_sources::REQUIRED` 15 条（`E = mc^2`；`x^2+y^2=z^2`；`\frac{1}{2}`；`\frac{a+b}{c+d}`；`\frac{1}{1+\frac{1}{x}}`；`\sqrt{x^2+y^2}`；`\sqrt[3]{x}`；`x_i^2`；`\sum_{i=1}^{n}i`；`\int_0^1 x^2 dx`；`\lim_{x\to0}\frac{\sin x}{x}`；`\frac{-b\pm\sqrt{b^2-4ac}}{2a}`；`\begin{pmatrix}a & b \\ c & d\end{pmatrix}`；`\frac{1}{2}`；`\frac{a+b}{c+d}`）写出后重读结构相等（`latex.rs` 的 `the_promised_formulas_round_trip`、`structures_round_trip`）。
- **LaTeX → AST → MathML → AST**：同一组 15 条，行内与块级各一次，重读节点与 display 都相等（`mathml.rs` 的 `a_linear_formula_written_as_mathml_reads_back`）。
- **LaTeX → AST → UnicodeMath → AST**：同一组 15 条（`convert.rs` 的 `every_syntax_writes_and_reads_back`）。
- **UnicodeMath 输入 → AST → 写出 → 重读**：`unicode_math.rs` 的 `a_linear_formula_round_trips_through_the_writer` 覆盖分数、括号、角标、根式、上下限、矩阵与文本。
- 页面层：`RichEditBox` 单测覆盖 MathML / UnicodeMath 节点保存恢复后 `source` 与 `syntax` 不变，并再经 `resolved()` 取值；画廊自带的那条 `mml:` 样本是 `mathml.rs` 的 `the_gallery_formula_reads_with_its_display_and_colours`（8 个子节点全部保留，`mfenced` 成为 `Delimited`）。

**有损点要如实说明**：MathML 的布局提示属性（上表「只容忍」项）与 `annotation` 文本不进入 AST，写出后不再保留；`mphantom` / `merror` 等同为包裹层，语义子节点留下而错误标记不保留；`menclose` 的盒形装饰不保留；`mfenced` 的 `separators` 会变成 body 里的运算符子节点，写出时是 `mrow` 加围栏 `mo` 而非 `mfenced`，读者看到的字符与分组不变。这些是 declared subset 的边界，不支持的元素或结构不做静默改写，直接返回错误。

## 与 RichEditBox 的关系

`rich_edit_set_mathml` / `rich_edit_get_mathml`、`rich_edit_set_unicode_math` / `rich_edit_get_unicode_math`、`rich_edit_get_latex` 与 `rich_edit_insert_math_input` / `rich_edit_replace_math_input` / `rich_edit_math_in_syntax` 把上述转换接到会话上：它们先读入、检查能否排版，再在**一次 transaction** 里写入节点。MathML 或 UnicodeMath 原文不超过 `MAX_EXPRESSION_LEN` 时节点保存原文（`syntax` 分别为 `mathml` / `unicodemath`）；更长的 MathML 只保存它读出的规范 LaTeX，因为节点属性存原文的预算按 LaTeX 上限定。具体行为、错误原子性与自动构建时机见[数学编辑子系统](math-editing.md)与 [RichEditBox 规范](../controls/rich-edit-box.md)。

未覆盖（此格式层之外）：OMML、RTF 公式、Content MathML 语义、完整 UnicodeMath、MathML 的布局 / 对齐属性保真与可编辑 MathML 树。`MathBlock` 与 `RichInline::Math` 只消费 `MathExpression`，因此三种语法构造的表达式都可直接排版；结构化光标由 `RichEditBox` 的 `MathNodeView` 提供（见[数学编辑子系统](math-editing.md)），不改变这些格式转换入口。
