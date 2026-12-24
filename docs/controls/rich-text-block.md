# RichTextBlock

只读富文本。WinUI 的 `Microsoft.UI.Xaml.Controls.RichTextBlock` 由块内的 `Paragraph`、`Span`、`Run`、`LineBreak`、`Hyperlink` 和 `InlineUIContainer` 组成。本库用纯 Rust 的静态内容模型描述这棵树，再交给一个 NSH 原生文本节点排版；不支持编辑或 `RichTextBlockOverflow`。

实现位于 [`src/controls/rich_text_block.rs`](../../src/controls/rich_text_block.rs)，独立样张是 [`showcase/src/bin/rich_text_block.rs`](../../showcase/src/bin/rich_text_block.rs)，Windows 探针是 [`scripts/windows/smoke_rich_text_block.py`](../../scripts/windows/smoke_rich_text_block.py)。

## 入口

```rust
let content = RichText::new()
    .paragraph(RichParagraph::new().bold("Title").run(": "))
    .paragraph(
        RichParagraph::new()
            .run("Read the ")
            .hyperlink(RichHyperlink::new("https://example.com").run("documentation"))
            .run("."),
    );

fluent_rich_text_block(
    content,
    RichTextBlockSettings::new()
        .wrapping(TextWrapping::Wrap)
        .selectable(true),
)
```

签名是 `fluent_rich_text_block(content: impl Into<RichText>, settings: RichTextBlockSettings) -> impl Element + Styled`。`RichText`、`RichParagraph` 也实现了从字符串及常用内容的 `From`，可以直接传 `"plain text"`。**内容不是 `Prop`**：改内容需要重建元素；块级属性通过 `settings` 中的 `Prop` / 计算值响应式更新。

## 内容模型

| 类型 | 对应 WinUI | 用法 |
| --- | --- | --- |
| `RichText` | `RichTextBlock.Blocks` | 有序段落列表；`new()`、`paragraph(impl Into<RichParagraph>)`；`plain_text()` 递归拼接段落（段落间用 `\n`，忽略内嵌 UI）。From `&'static str` / `String` / `RichParagraph` / `Vec<RichParagraph>`。 |
| `RichParagraph` | `Paragraph` | 一组 `inlines` 与继承用的 `style`。`new()`、`plain(text)`、`run`、`styled_run`、`span`、`bold`、`italic_text`、`underlined`、`hyperlink`、`line_break`、`inline_ui`、`math`，以及样式构建器。 |
| `RichRun` | `Run` | 一份 `text` 加 `RichTextStyle`。`new(text)`、转发样式构建器（`bold`、`semibold`、`italic`、`underline`、`strikethrough`、`font_size`、`foreground` 等）。 |
| `RichSpan` | `Span` | 递归的 `inlines` 加 `style`；`new()`、`child(impl Into<RichInline>)`、`style` 及样式构建器。没有 `run`、`hyperlink` 或 `inline_ui` 便捷方法，用 `child` 包装子项。样式继承到子项，子项可覆盖。 |
| `RichInline` | `Inline` | 枚举 `Run`、`Span`、`Bold(Vec<...>)`、`Italic(Vec<...>)`、`Underline(Vec<...>)`、`Hyperlink`、`LineBreak`、`InlineUi(Box<AnyElement>)`、`Math(MathExpression)`；`RichInline::ui(element)` 包装任意元素，`RichInline::math(expression)` / `RichParagraph::math(...)` 插入公式。 |
| `RichHyperlink` | `Hyperlink` | `new(uri)` 打开 URL；`action(on_click)` 仅回调。还可 `uri`、`on_click`、`run`、`child` 及样式构建器。 |
| `RichTextStyle` | 文本格式属性 | 全为 `Option`，`None` 表示继承：`font_family`、`font_size`、`font_weight`、`font_style`、`foreground`（静态 `AdaptiveColor`）、`character_spacing`、`line_height`、`decorations`。`bold()` / `italic()` 等是快捷设置。 |
| `TextDecorations` | `TextDecorations` | 位集合：`NONE`、`UNDERLINE`、`STRIKETHROUGH`，支持 `|`，可同时有下划线与删除线。`underline()` / `strikethrough()` 各自只设置那一条线。 |

内联 `foreground` 是静态 `AdaptiveColor`；若要随信号变化，使用块级 `RichTextBlockSettings::foreground`。内联 `font_size` 是静态字号，块级字号可响应式更新并作为未覆盖子项的继承值。

### 换行与内嵌 UI

- 段落之间以及 `RichParagraph::line_break()` 用硬换行排版；`\n`、`\r`、`\u{2029}` 也按硬换行处理。显式硬换行在 `NoWrap` 下仍然生效。
- `RichInline::ui(element)` 把一个原生元素嵌入同一文本流（例如贴合行高的徽标），其文本内容不进入 `plain_text()`。
- `hyperlink.uri(...)` 先执行可选回调，再交给平台的默认 URL 处理；`RichHyperlink::action(callback)` 不导航。链接默认有主题下划线，搭 `foreground`（静止态）或 `decorations` 可覆盖外观。

### 行内公式

`RichInline::Math(MathExpression)` 把一条公式作为行内附件排进同一段落，与文字共享一个文本节点。公式原文可以是 LaTeX，也可以是 UnicodeMath 或 MathML（`.unicode_math(…)` / `.mathml(…)`），排版前统一换算成 LaTeX，见[数学格式与转换](../subsystems/math-formats.md)：

```rust
let content = RichText::new().paragraph(
    RichParagraph::new()
        .run("根据质能方程 ")
        .math("E = mc^2")
        .run(" 可以得到质量与能量的关系。"),
);
```

- 一段里可以放多枚公式，也可以与 `Run`、`Span`、`Bold`、`Hyperlink`、`InlineUi` 混排；中文、英文、数字照常换行。
- 公式字号来自所在段落的继承字号（`RichTextStyle::font_size` 或块级 `font_size`），颜色继承文字色，所以亮 / 暗 / 高对比度切换不需要重建内容。
- 较高的公式（分式、根号、求和）会撑高所在行，不会压住相邻行；盒子以 `MATH_AXIS = 0.25em` 对准数学轴，见[数学排版子系统](../subsystems/math-rendering.md)。
- `plain_text()` 与复制文本投影为 `$…$`，公式源码不会丢；`RichInline::Math` 不算显式硬换行，不影响 `max_lines` 计数。
- 内容仍是静态的：换公式要重建 `RichText`；需要可响应式的单枚公式时用独立的 [`MathBlock`](math-block.md)。

## 块级属性

`RichTextBlockSettings` 是 `Copy + Default`。`new()` 给出 WinUI 裸 `RichTextBlock` 默认值：

| 字段 | 类型 | 默认 | 响应式 | 说明 |
| --- | --- | --- | --- | --- |
| `font_size` | `Prop<f32>` | 14 | 是 | DIP |
| `font_weight` | `FontWeight` | Normal | 否 | `semibold()` 快捷方式 |
| `font_family` | `Option<Prop<SharedString>>` | `None` | 是 | 未设为平台默认字体 |
| `font_style` | `FontStyle` | Normal | 否 | `italic()` 快捷方式；Normal 显式写回，避免继承祖先斜体 |
| `foreground` | `Option<Prop<AdaptiveColor>>` | 主题主文本色 | 是 | |
| `wrapping` | `TextWrapping` | `NoWrap` | 否 | `Wrap` / `WrapWholeWords` 都映射自然换行；NoWrap 不折行 |
| `trimming` | `Prop<TextTrimming>` | `None` | 是 | 与 `max_lines`、可用宽度共同作用 |
| `alignment` | `TextAlignment` | Left | 否 | 包含 Center / Right / Justify；整块对齐 |
| `text_indent` | `Prop<f64>` | 0 | 是 | DIP；NSH 在每个非空段前加前导边距 |
| `max_lines` | `Prop<u32>` | 0（不限） | 是 | 跨段与硬换行计数；`NoWrap` 且无硬换行时只排一行 |
| `line_height` | `Prop<f64>` | 0（自然） | 是 | DIP，显式值交给 NSH 行高 |
| `character_spacing` | `Prop<f64>` | 0 | 是 | 1/1000 em，复用 TextBlock 的换算 |
| `padding` | `Prop<Edges<f32>>` | 全 0 | 是 | `padding_all` 快捷方式 |
| `selectable` | `bool` | false | 否 | `IsTextSelectionEnabled`；显式 `select_none` |
| `selection_color` | `Option<Prop<Hsla>>` | 平台默认 | 是 | 仅 `selectable` 为真时设置 |

## 排版、无障碍与动效

- 整块只挂一个 NSH 文本节点：段落、span、链接都是这一个节点里的文本范围，因此换行、截断和选择能跨越段落；不会为每个段落建独立可访问节点。UIA 暴露整段只读 `Text`，不进入 Tab 顺序（`selectable(false)` 是默认值）；选择文字交给 NSH，`selectable(true)` 后才可选中，选择高亮色直接更新。
- 链接是 NSH 文本链接范围，有 `Link` 角色和主题静止／悬停／按下色，由 NSH 文本按压激活；`on_click` 在打开 URI 前运行。链接不是独立的键盘停点或 UIA Invoke 节点，本控件没有实现 Tab／Enter／Space 在行内链接间导航（对照独立控件 [HyperlinkButton](hyperlink-button.md)，后者有自己的焦点与键盘激活路径）。内嵌 UI 是普通子元素，保留自己的角色与交互。
- 对齐、字重、字体族、缩进和装饰来自 NSH 文本样式；字体回退与裁剪由 NSH 负责。
- **动效**：WinUI `RichTextBlock` 模板没有入场、状态补间或文本过渡；本实现也不添加动画。链接悬停／按下是主题颜色即时切换；`--reduced-motion` 下同一路径。这是独立验收项，不是附加到响应式更新上的过渡。

## 已知偏差

- **单一文本节点**：段落对齐、段落左右缩进、段落 margin 与逐段样式没有独立的 layout box；`RichParagraph.style` 只作为可继承文本格式使用，块级 `alignment` 作用于所有段落。`TextIndent` 是 NSH 每个非空段落的前导边距，不是仅整块第一行的缩进。无法在一个 `RichTextBlock` 的同一位置流式接续另一个 overflow 容器。
- **属性子集**：没有 `RichTextBlockOverflow`、`OverflowContentTarget`、`Columns`、`IsTextScaleFactorEnabled`、`IsColorFontEnabled`、`OpticalMarginAlignment`、`TextLineBounds`、文本装饰以外的高级排版属性、选择指针 API、复制命令或 hyperlink 的焦点视觉自定义。`CharacterSpacing` 用固定点偏移近似，不改变每个字形的推进量。
- `rich_text` 的内容是静态构建数据，响应式能力仅覆盖上表标注的块级 `Prop` / 计算值属性；对单个 inline 做动态切换需重建 `RichText`。
- `WrapWholeWords` 等同 `Wrap`，`WordEllipsis` 沿用共享的字符截断映射（与 [TextBlock](text-block.md#已知偏差) 相同）。
- `InlineUi` 的基线、裁剪和换行占位由 NSH 的内嵌视图排版决定；其内部控件不参与文本选择和 `plain_text()`。
- **行内公式的垂直位置是近似**：NSH 的 `TextAttachment` 只有 `Baseline` / `TextTop` / `TextBottom` / `Middle` 四种对齐，没有公开的任意基线入口，因此公式盒用 `MATH_AXIS = 0.25em` 中置对齐。同一行混用多种字号时公式基线会有 1–2 DIP 级别的偏差；也没有结构化公式编辑（不能进入分子 / 分母 / 根号）。WinUI 的 `RichTextBlock` 没有公开行内公式 API，这里是库扩展。
- 本轮只在 Windows 11 26300.10251、150% DPI、Segoe UI、NSH 0.9.0 上验证。四种外观中高对比度为库内 `with_high_contrast_preview()`，减少动效为 `--reduced-motion` 预览标志。

## 验证

- 纯函数单元测试 9 项：装饰位运算、默认值、构建器全属性映射、段落／嵌套 span／链接的纯文本投影、多段与硬换行检测，以及公式源码进入纯文本投影、公式不算硬换行、段落混排 run / 公式 / 内嵌 UI 并成功构建。
- Windows 样张 [`rich_text_block.rs`](../../showcase/src/bin/rich_text_block.rs) 把强体、斜体、下划线、删除线、彩色 code、嵌套 span、硬换行、主题链接、action 链接、行内徽标与响应式外观放在一起；探针只投递窗口消息并用 `PrintWindow` / UIA 读回，不移动系统鼠标或键盘。它验证 light / dark / high-contrast-preview / reduced-motion 的绘制与背景、`FontSize` 16↔24、`foreground` 由墨色变为强调色、`MaxLines` 0↔3 的响应式重绘，以及样张顶层文本动作触发回调。UIA 还核对控件角色／名称与状态行。
- **未覆盖**：通过投递的窗口消息点击 NSH 嵌套 inline span 的链接未观察到激活（NSH 0.9.0 在该宿主的行为）；样张与像素检查确认链接文本和颜色画出，但没有据此宣称自动验证了指针或真实系统屏幕阅读器激活链接。行内链接本身不提供 Tab/Enter/UIA Invoke 独立激活；没有测试真实指针／键盘、触控、macOS、150% 外的 DPI、真实系统高对比度或输入法。
- `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked`、`cargo build --workspace --bins --locked` 与库级 `RUSTDOCFLAGS=-D warnings cargo doc -p fluent-nsh --no-deps --locked --offline` 通过；记录见 [`docs/validation-windows.md`](../validation-windows.md#richtextblock)。
