# 数学排版子系统

公式排版由三个可独立测试的阶段组成，控件只消费它们的公开结果：

```text
MathExpression（源码 + syntax + display）──resolved──▶ LaTeX ──parse──▶ 节点树 ──layout──▶ MathLayout（em 盒模型）──draw──▶ NSH Painter ──▶ canvas
```

LaTeX 表达式直接进入解析；UnicodeMath / MathML 表达式（Phase 2）先由 `MathExpression::resolved()` 转成 LaTeX 再解析，文档里保存的仍是调用方写下的原文。格式范围、转换入口与往返保证见[数学格式与转换](math-formats.md)。

| 阶段 | 位置 | 输入 / 输出 |
| --- | --- | --- |
| 解析 | [`src/math/layout.rs`](../../src/math/layout.rs)（调 `ratex_parser`） | LaTeX `&str` → 节点树；失败给出 `MathError::Syntax`。非 LaTeX 语法先经 [`src/math/convert.rs`](../../src/math/convert.rs) 的 `read_math_input` 与 `resolved()` 落成 LaTeX |
| 布局 | 同上（调 `ratex_layout`） | 节点树 + `MathStyle` → `MathLayout { width, above, below, top, baseline }`（em） |
| 绘制 | [`src/math/renderer.rs`](../../src/math/renderer.rs) | `MathLayout` + 字号 → `Painter`（只含几何，无颜色常量） |
| 元素 | [`src/math/element.rs`](../../src/math/element.rs) | 三种入口共用的 `AnyElement`（MathBlock / RichTextBlock 行内 / RichEditBox 节点视图） |
| 缓存 | [`src/math/cache.rs`](../../src/math/cache.rs) | 两级线程内 LRU，各 128 项 |
| 字体 | [`src/math/fonts.rs`](../../src/math/fonts.rs) | zstd 包 → 19 个 `'static` 字体面，进程内一次 |
| 文档节点 | [`src/math/node.rs`](../../src/math/node.rs) | `mathInline` / `mathBlock` 的 schema、属性和纯文本投影 |

## 不变量

- **几何唯一来源**：宽度、高度、基线、字形大小都出自同一次 `to_display_list`。控件不做 `height = lines × 常数`、`width = chars × 常数` 或针对某个样例写死的偏移。
- **颜色不在几何里**：TeX 默认黑在绘制时映射为 NSH `CurrentColor`，由画布继承的文字色解析；只有显式 `\color{...}` 是字面颜色。因此切主题不重排。
- **背景透明**：只画字形、横线和路径，没有底色或填充矩形。
- **可恢复的数据只是源码**：画布、缓存中的 `Painter`、以及任何渲染结果都不是文档数据；文档里存的是 `source`（LaTeX / UnicodeMath / MathML 原文）、`syntax` 与显示属性。转换出的 LaTeX 只是派生视图，不写回节点。
- **失败可见且可继续**：解析 / 布局失败返回 `MathError`，调用方渲染源码文本；从不 panic，也不吞掉用户的表达式。

## 行内基线

NSH 的行内附件（`TextAttachment`）只有四种对齐：`Baseline`（盒子底边落在行基线上）、`TextTop`、`TextBottom`、`Middle`（垂直中点放在 `x_height / 2` 之上）。`nsh-core` 没有公开 API 让调用方指定任意附件基线——只有内部确有文本的子树才会记录自基线。

因此行内公式采用与 NSH 自带数学文本相同的近似：把盒中线对准数学轴 `MATH_AXIS = 0.25em`（KaTeX 定义），用 `align_middle` 交给 NSH 排版。代价是：公式基线跟随所在文本行的 `x_height`（Windows 文本引擎回退为 `0.5 × 字号`），当同一行混用多种字号、或公式内部自带深度不对称时，垂直位置会有亚像素到 1–2 DIP 的偏差。这是 NSH 的限制，不是用魔法偏移掩盖的结果；替代路径（自建完整的行内盒模型）需要改动 NSH 底层，未在本次范围内。

## 字体

| 项 | 值 |
| --- | --- |
| 来源 | `nsh_base::MATH_FONTS`（230 782 字节 zstd 包） |
| 内容 | 19 个 KaTeX TTF：`AMS-Regular`、`Caligraphic-Regular`、`Fraktur-Regular/Bold`、`Main-Bold/BoldItalic/Italic/Regular`、`Math-BoldItalic/Italic`、`SansSerif-Bold/Italic/Regular`、`Script-Regular`、`Size1..4-Regular`、`Typewriter-Regular` |
| 许可 | SIL Open Font License 1.1（Design Science 2009–2010、Khan Academy 2014–2018），允许打包，不可单独售卖 |
| 解码 | `zstd::decode_all` → 19 × (u32 长度 + TTF) → `Vec::leak` 成 `'static` → `skrifa::FontRef` |
| 查询 | `ratex_font::katex_ttf_glyph_char` 给出码位对应字形，`skrifa::OutlineGlyphCollection` 给出轮廓 |

不读系统字体，所以不依赖 Cambria Math 是否安装，也不会因机器缺数学字体而出现方框；代价是字形与 WinUI 的 Cambria Math 不完全一致。

## 缓存

- `LAYOUTS: (source, syntax, display) → Arc<MathLayout>`。
- `PAINTERS: (source, syntax, display, font_size bits) → Rc<Painter>`。
- 两者都是线程内 `RefCell<Bounded<…>>`，容量 `MATH_CACHE_CAPACITY = 128`，按插入顺序淘汰最旧项；错误不进缓存。
- 颜色、主题、对齐不在键里：改颜色或主题不需要重排也不需要重画几何。
- `math_layout_cache_len()` / `math_paint_cache_len()` / `clear_math_cache()` 供测试与诊断；后者只清本线程。
- `Painter` 持有 NSH 活结点，所以缓存用 `Rc` 而不是跨线程共享；公式绘制发生在 UI 线程。

## 文档节点

`mathInline` 是 `group: inline` 的原子节点，`mathBlock` 是 `group: block` 的原子叶子；二者属性一致：

| 属性 | 类型 | 说明 |
| --- | --- | --- |
| `source` | 字符串 | 原文，唯一权威数据：LaTeX、UnicodeMath 或 MathML |
| `syntax` | 字符串 | `latex`（默认，缺省也按它读）、`unicodemath`、`mathml` |
| `display` | 字符串 | `inline` / `block` |
| `version` | 数字 | 当前 `1`；缺失或旧值仍按 `source` 读取 |

`to_dom` 输出 `<span data-tex data-syntax data-display>` / `<div …>`，`parse_dom` 反向读回；`render_text` 让 `slice_to_text` 与富文本复制得到 `$…$` / `$$…$$`，而不是丢成空白。
