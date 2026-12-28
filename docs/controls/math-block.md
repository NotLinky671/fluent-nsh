# MathBlock

一个公式的排版与绘制。WinUI 3 **没有公开的数学控件或数学文本 API**：`RichEditBox` 的公式显示由内部数学渲染器完成，`Microsoft.UI.Xaml.Controls` 里没有 `MathBlock`，也没有可调用的数学排版接口。因此这是本库自己的扩展，不是 WinUI 控件的复刻；名字、属性和偏差都按本库的约定记录。`MathExpression` 接受 LaTeX、UnicodeMath 与 MathML 三种原文，后两种在排版前换算成 LaTeX，文档里仍保存原文——范围见[数学格式与转换](../subsystems/math-formats.md)。

实现位于 [`src/math/`](../../src/math) 与 [`src/controls/math_block.rs`](../../src/controls/math_block.rs)，样张是 [`showcase/src/bin/math_block.rs`](../../showcase/src/bin/math_block.rs)，Windows 探针是 [`scripts/windows/smoke_math_block.py`](../../scripts/windows/smoke_math_block.py)。上游参考：[WinUI RichEditBox 概览](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/rich-edit-box)、[microsoft-ui-xaml](https://github.com/microsoft/microsoft-ui-xaml)。公式输入按 LaTeX 写法接受，不声称与 WinUI 的 OMML / MathML 表示互通。

## 入口

```rust,ignore
use fluent_nsh::controls::{MathAlignment, MathBlockSettings, fluent_math_block};
use fluent_nsh::math::{MathDisplayMode, MathExpression};

let formula = fluent_math_block(
    MathExpression::new(r"\frac{-b \pm \sqrt{b^2 - 4ac}}{2a}").display_mode(MathDisplayMode::Block),
    MathBlockSettings::new().font_size(20.0).alignment(MathAlignment::Center),
);
```

签名：`fluent_math_block(expression: impl Into<Prop<MathExpression>>, settings: MathBlockSettings) -> impl Element + Styled`。**公式源码只来自第一个参数**，`MathBlockSettings` 不重复持有表达式；`font_size`、`foreground` 是计算值，构建器给初值，之后可传信号响应式更新。

`MathExpression` 由源码、语法种类与内联 / 块级模式组成：

| 项 | 值 | 说明 |
| --- | --- | --- |
| `new(source)` | 任意源码 | 默认 `MathSyntax::Latex` + `MathDisplayMode::Inline`。 |
| `.syntax(MathSyntax::…)` | `latex`（默认）、`unicodemath`、`mathml` | 三种写法；`from_str` 也接受 `tex` / `LaTeX`、`unicode-math` / `linear`、`mathml3`。非 LaTeX 原文由 `.resolved()` 换算后再排版。 |
| `.display_mode(MathDisplayMode::Inline)` | `inline` | 文本流里的行内公式。 |
| `.display_mode(MathDisplayMode::Block)` | `block` | 独立一行的展示公式；控件按 `alignment` 定位。 |
| `.source()` / `.trimmed()` | `&str` | 原始源码；排版时去掉首尾空白。 |
| `.plain_text()` | `$…$` / `$$…$$` | 纯文本投影，与 `RichEditBox` 的行内 / 块级节点一致。 |

## 引擎：RaTeX + KaTeX 字体

排版链是三步互不依赖的纯 Rust 代码：

1. `ratex_parser::parse` 把 LaTeX 源码解析成节点树。
2. `ratex_layout::layout` 用 KaTeX 的字体度量排出盒模型，`validate_layout` 复查资源上限，`to_display_list` 生成以 em 为单位、原点左上、基线在 `y = height` 的绘制指令。
3. `skrifa` 把 19 个 KaTeX 字体的字形轮廓填充进 NSH 的 `canvas`：`MathLayout` 只描述几何，`draw` 只画几何，颜色在绘制时解析成继承的文字色。

选 RaTeX 的实测依据（不是偏好）：

- 输入就是 LaTeX，和 WinUI 公式编辑、本库文档示例同一套写法，不需要字符串替换。
- 依赖闭包小：相对基线只新增 18 个 crate，不引入排版系统、字体数据库或脚本运行时。
- 不需要文件系统、网络或 `World` 抽象：解析与排版各是一次函数调用，天然适合「一行公式」，不会把整篇文档的编译器暴露给公式字符串。
- 对照方案 Typst 本机实测不可行：`cargo build --release` 首次 170 579 ms 且编译失败（要实现 `World`：`file(FileId)`、`VirtualPath` 返回值、`today(Option<Duration>)`、`Library::builder` 配 `LibraryExt`），语法是 Typst 自己的 `$ frac(1, x) $` 而不是 LaTeX。

明确排除的路线：WebView / 内嵌浏览器 / JS / MathJax、在线公式服务、TeX Live 或 MiKTeX 外部进程、把公式预渲染成截图。它们会带来运行时依赖、可执行内容或无法恢复的文档数据。

## 支持的语法与结构

接受 KaTeX 的 LaTeX 数学子集。有往返测试承诺的 15 个式子（含 `\frac{1}{2}` 与 `\frac{a+b}{c+d}`）：

| 能力 | 源码 |
| --- | --- |
| 上标 / 组合脚本 | `E = mc^2`、`x_{i}^{2}` |
| 二元运算关系 | `x^2 + y^2 = z^2` |
| 分式与嵌套分式 | `\frac{a}{b}`、`\frac{1}{1 + \frac{1}{x}}` |
| 根号（含高次根） | `\sqrt{x^2 + y^2}`、`\sqrt[3]{x}` |
| 希腊字母与关系符号 | `\alpha + \beta = \gamma` |
| 求和 / 积分 / 极限与上下限 | `\sum_{i=1}^{n} i`、`\int_{0}^{1} x^2 \, dx`、`\lim_{x \to 0} \frac{\sin x}{x}` |
| 二次公式 | `\frac{-b \pm \sqrt{b^2 - 4ac}}{2a}` |
| 矩阵与列对齐 | `\begin{pmatrix} a & b \\ c & d \end{pmatrix}` |

分式横线、根号伸缩、上下限位置、矩阵列对齐、脚本字号都由 KaTeX 度量决定，不是用多个 `TextBlock` 拼出来的：整条公式是**一张画布**，宽、高、基线与字形大小来自同一份布局。

不支持：MathML / OMML 导入导出、`RichEditMathMode::MathOnly`、结构化光标（进入分子 / 分母 / 根号内部）、数学工具栏、RTF 公式、手写识别。

## 字体与许可

- 19 个 KaTeX 字体（`Main-Regular`、`Math-Italic`、`Size1..4` 等）来自 [KaTeX](https://github.com/KaTeX/KaTeX)，**SIL Open Font License 1.1**，版权归 Design Science, Inc.（2009–2010）与 Khan Academy（2014–2018）；允许随软件打包，不允许单独售卖字体，复制时保留版权与许可。
- 字体字节由 NSH 0.11.1 的 `nsh_base::MATH_FONTS` 提供：一个 230 782 字节的 zstd 包，运行时解出 19 个 TTF，泄漏成 `'static` 后在进程内缓存。不读取系统字体，因此不依赖 Cambria Math，也不会因为机器没装数学字体而缺字。
- 没有把任何系统商业字体复制进仓库；数学字形全部是 OFL 字体。

## 排版模型

`MathLayout` 以 em 给出公式自带宽高与基线：`width`、`above`（基线以上）、`below`（基线以下）、`top`（公式自身顶部在盒内的偏移）、`baseline`（等于 `above`）、`display`。控件按字号取像素：

- **行内**：盒中线落在数学轴（`MATH_AXIS = 0.25em`，KaTeX 的轴高）上：`half = max(height − 0.25, depth + 0.25) + 0.05`，上下各留 `OVERSHOOT = 0.05em` 给 `0`、`6` 这类圆字形出格。元素用 NSH 的 `align_middle` 交给行内附件排版，周围文本换行与行高增长由 NSH 文本节点计算。
- **块级**：盒高是实际高度加 `OVERSHOOT`，默认在槽内居中（`MathAlignment::Center`），也可 `Start` / `End`。
- **不会出现**固定高度、按字符数估算宽度、按某个字体写死的像素基线偏移；盒子的每一项都同源于一次排版。

`math_size(&expression, size) -> Result<(f32, f32), MathError>` 返回控件将占用的宽高（DIP），样张的实时预览用它显示测量结果并区分解析错误。

## 属性

| 字段 | 类型 / 默认值 | 响应式 | 说明 |
| --- | --- | --- | --- |
| `font_size` | `Prop<f32>` / `16.0` | 是 | 1 em 的字号（DIP）；非有限、0 或负值回退 16。 |
| `foreground` | `Option<Prop<AdaptiveColor>>` / `None` | 是 | 覆盖继承的文字色；未设时用主题 `ink`。 |
| `alignment` | `MathAlignment` / `Start` | 否 | 只在块级模式生效；行内公式的槽就是它自己的宽度。 |

`MathAlignment` 取值 `Start` / `Center` / `End`，对应 `justify_start` / `justify_center` / `justify_end`，不改变公式本身的排版。

## 颜色、主题与动效

- 背景透明：只画字形、横线与根号，没有底色，也没有白色方块。
- TeX 的默认黑不是写死的黑色：绘制时映射成 NSH 的 `CurrentColor`，解析成画布继承的文字色（`foreground` 或主题 `ink`）。所以亮 / 暗 / 高对比度切换只换颜色，**不重新排版**；显式 `\color{...}` 仍是字面颜色。
- 颜色、字号与显示模式都在 `dynamic` 里读取；表达式在内联 / 块级之间切换会重建外层容器，不只是重画。
- **动效**：没有进场、缩放、渐变或逐帧排版动画。公式是排出来的，不是过渡出来的；切换主题、字号、表达式都即时落到新帧。`--reduced-motion` 截图与 light 逐字节相同。WinUI 没有公开数学控件，也就没有可对照的公式过渡，因此这里不声称「原版有动画」。

## 无障碍

- 绘制元素是 `AccessibilityRole::Text`，可访问名称是 `$…$` / `$$…$$` 形式的纯文本源码，方便读屏按公式播报；`copy_text` 是公式源码，复制得到可再次排版的 LaTeX，而不是像素。
- 解析失败时元素退化成源码文本，可访问描述带错误原因，文档内容不丢。
- 公式不进入 Tab 顺序，也没有独立焦点；它随所在文本 / 字段被读屏整体读取。

## 错误与滥用输入

`MathError` 分四类：`Empty`（源码为空）、`TooLong { len, max }`（超过 `MAX_EXPRESSION_LEN = 4096`）、`Syntax`（解析失败，带位置）、`Layout`（校验失败、尺寸非有限或盒超过 100 000 DIP）。

底层约束（RaTeX 自带，不重复实现）：输入嵌套深度 32，排版工作量与输出条目各 65 536，`validate_layout` 在排版后复查。因此空串、未闭合括号、未知命令、超长表达式、过深嵌套、缺字体、非法字号、超大盒都不会 panic：控件回退到源码文本，其余公式继续排版，编辑不中断。错误信息只写位置与原因，不记录整篇文档。

## 性能与缓存

两级按线程的 LRU 缓存（各 128 项）：布局按 `(源码, 语法, 显示模式)`，绘制按 `(同上, 字号位模式)`。颜色不在键里，所以切主题命中缓存；字体每个进程只解一次。

本机实测（Windows 11 x64 26300.10251，release，`rustc 1.98.0`）：

| 场景 | 结果 |
| --- | --- |
| 首次解 19 个字体 | 1.77 ms，工作集 3 936 → 6 072 KB |
| 再次取字体 | 0.000 ms |
| 首个 `E = mc^2`（字体已就绪） | 0.647 ms；缓存命中 0.0027 ms |
| 二次公式冷 / 热 | 0.140 ms / 0.0033 ms |
| 100 个不同公式 | 5.5 ms（0.06 ms 每个）；再来一次 0.46 ms |
| 同一公式 6 个字号 | 0.22 ms（布局复用，只重画） |
| 连续 500 个不同公式后 | 两块缓存各 128（有界），工作集 9 592 → 11 640 KB |
| 50 次用户级插入 | 0.48 ms（0.010 ms 每次） |

测量方式：临时 `showcase` 二进制用 `std::time::Instant` 计时、`GetProcessMemoryInfo` 读工作集；数字只代表本机，不作为跨机器承诺。缓存有界是设计约束：窗口外最旧项被淘汰，不随文档长度增长。

## 已知偏差

- **WinUI 没有对应控件**：本控件是库扩展。WinUI 的公式能力在 `RichEditBox` 内部（公式段落、`RichEditMathMode`、数学工具栏），本库不复制那套 OMML 文档模型。
- **只取 LaTeX**：不接受 OMML / MathML / Office 公式 XML，也不导出；与 WinUI 公式段落互换内容未实现。
- **整条公式是一个节点**：没有结构化光标，不能进入分子、分母、根号内部逐项编辑；`RichEditBox` 里公式作为原子节点整体选中、删除、替换。
- **不提供数学输入法 / 工具栏 / 手写**：调用方给源码字符串；样张用普通 `TextBox` 改源码。
- **字体固定为 KaTeX**：不跟随系统 Cambria Math，字形外观与 WinUI 公式不完全一致；换字体需要另一套度量，未实现。
- **NSH 行内附件只能按对齐方式定位**：公开 API 没有「任意基线」入口，行内公式用 `MATH_AXIS` 中置近似行内公式基线；证据见[子系统说明](../subsystems/math-rendering.md)。
- 本轮只在 Windows 11 26300.10251、150% DPI、NSH 0.9.0 Canvas 上验证；高对比度是库内 `with_high_contrast_preview()` 预览，不是真实系统主题。

## 验证

- **数学模块单元测试**：13 个承诺公式全部排版成功、内联 / 块级盒不同、盒真正包住公式、字号缩放、错误源码、过深嵌套与超长输入被拒、字体解码与未知字体、缓存命中 / 上限 / 错误不缓存、绘制与尺寸复用，以及公式节点在文档里的属性往返与纯文本投影。
- **原生非交互探针**：`python scripts/windows/smoke_math_block.py --exe target/debug/math_block.exe --out target/math-block-probe` 退出 0；覆盖四种外观与画廊，检查背景、公式盒尺寸、字形墨色、选中反色、字号响应与测量行。数据见[最终 Windows 记录](../validation-windows.md#mathblock)与 `target/math-block-notes/probe.log`。
- 工程检查见同一记录的「工程检查」小节。
