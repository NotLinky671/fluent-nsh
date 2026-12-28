# TextBox

对应 WinUI 3 的 `TextBox`（上游模板快照 `144a053`）：单行输入、可选标题、清空按钮、多行输入，以及字号、字体、字形、字距与前景色的排版属性。字段复用本库的[共享输入外壳](../../src/controls/text_field.rs)，外观和交互按 TextBox 模板实现；源码在 [`src/controls/text_box.rs`](../../src/controls/text_box.rs)，独立样张在 [`showcase/src/bin/text_box.rs`](../../showcase/src/bin/text_box.rs)。本库跨平台的样张与示例不含 Windows 原生探针脚本，验证记录见[本轮验证](../validation-windows.md#textbox)。

## 入口与参数

### `fluent_text_box`

```rust
fluent_text_box(
    header: impl Into<Prop<Option<SharedString>>>,
    text: Signal<String>,
    settings: TextBoxSettings,
    change: impl Fn(SharedString) + 'static,
) -> View
```

`header` 是字段上方的标题，也作为输入框的无障碍名称；`None` 或空串不画标题，此时名称退回占位符。`text` 是调用方持有的当前值。`change` 在用户编辑后收到下一次文本；调用方在 `change` 回调内同步把它写回 `text`，这次编辑才会保留。

这是受控输入：一次被接受的编辑先更新本帧的草稿，并在渲染结束后等调用方写回；如果调用方不写回（或只写回一部分），下一帧重新以 `text` 为准。拒绝写回的调用方仍会为每次用户编辑收到 `change`，界面随后恢复旧值。程序化修改 `text` 会立即更新原生编辑器和清空按钮，不调用 `change`。

字段横向铺满父容器，默认最小宽度 64 DIP（与模板 `TextControlThemeMinWidth` 一致）。需要固定宽度时在外部加定宽视图：

```rust
view().w(px(300.0)).child(fluent_text_box(
    none(),
    text,
    TextBoxSettings::new().placeholder("Name"),
    move |next| text.set(next.to_string()),
))
```

标题可以绑定信号，切换为 `None` 或空串会隐藏标题并改变无障碍名称，不需要重建控件。

### `TextBoxSettings`

| 方法 | 类型 | 默认 | WinUI 属性与语义 |
| --- | --- | --- | --- |
| `placeholder` | `impl Into<Prop<SharedString>>` | `""` | `PlaceholderText`。值为空时显示；没有标题时也用作无障碍名称。 |
| `multiline` | `bool` | `false` | `AcceptsReturn=True` 与 `TextWrapping=Wrap`：允许回车换行并显示滚动条。字段高度随内容增长（见已知偏差）。 |
| `max_length` | `impl Into<Prop<u32>>` | `0` | `MaxLength`。零表示不限制；正数限制 Unicode 标量值（Rust `char`）数量。 |
| `readonly` | `impl Into<Prop<bool>>` | `false` | `IsReadOnly`：可选择、复制，不接受编辑；不显示清空按钮。 |
| `disabled` | `impl Into<Prop<bool>>` | `false` | `IsEnabled=false`：不取焦点、不接受编辑，值和标题切换为禁用配色。 |
| `spell_check` | `impl Into<Prop<bool>>` | `true` | `IsSpellCheckEnabled`。映射到原生编辑器的自动更正开关；不绘制 WinUI 的拼写波浪线。 |
| `selection_color` | `Option<Prop<Hsla>>` | `None` | `SelectionHighlightColor`。`None` 用主题聚焦色；`Some` 时选中文本的前景按模板改为 `TextOnAccentFillColorPrimary`，避免深色高亮上的深色文字。 |
| `font_size` | `impl Into<Prop<f32>>` | `14.0` | `FontSize`（DIP）。字段高度随字号增长，见外观表。 |
| `font_family` | `Option<impl Into<Prop<SharedString>>>` | `None` | `FontFamily`。`None` 用主题正文字体。 |
| `font_style` | `FontStyle` | `Normal` | `FontStyle`：`Normal` 或 `Italic`。 |
| `italic` | `bool` | — | `font_style` 的便捷写法。 |
| `character_spacing` | `impl Into<Prop<f64>>` | `0.0` | `CharacterSpacing`，以 1/1000 em 为单位；1000 等于一个字号宽。 |
| `foreground` | `Option<impl Into<Prop<AdaptiveColor>>>` | `None` | `Foreground`。只在静止状态生效：悬停与聚焦按模板的 `PointerOver` / `Focused` 状态切到主题墨色，禁用时 `disabled_text`，聚焦全选时 `on_accent`。 |
| `min_width` | `impl Into<Prop<f32>>` | `64.0` | `MinWidth`。设为 0 时由父布局决定。 |
| `accessibility_label` | `Option<impl Into<Prop<SharedString>>>` | `None` | 显式可访问名称。`Some` 时覆盖由标题或占位符推导的名称（ColorPicker 的通道字段由相邻标签命名时使用）；`None` 保持原规则。 |

每个 `Prop` 都可以在运行时随信号变化，字号变化会同步改变字段高度。`FontStyle` 复用 `text_block` 的公开枚举。

## 外观与布局

| 项 | 值 | 说明 |
| --- | --- | --- |
| 最小宽度 / 默认宽度 | 64 DIP / 填满父容器 | 与模板 `TextControlThemeMinWidth` 一致。 |
| 字段 | 圆角 4 DIP、1 DIP 描边，单行高度 `max(32, 13 + 4/3 × 字号)` | 使用共享 `text_field` 外壳、主题配色与 2 DIP 聚焦底边；14 DIP 时为 32 DIP，24 DIP 时为 45 DIP，与模板的行高公式一致。 |
| 标题 | 14 DIP、行高 20 DIP、下间距 8 DIP | 未禁用用 `ink`，禁用用 `disabled_text`。 |
| 文本 | 默认 14 DIP 常规，左内边距 10 DIP；右内边距 6 DIP，显示清空列时留 34 DIP | 清空列不参与文本内边距计算之外的排版。 |
| 清空命中区 | 30 × 字段高（多行时拉伸到字段高），贴字段右侧 4 DIP | 与输入区并列，不抢走原生编辑器的焦点、插入点或选区。 |
| 清空底板 | 列内左 0、右 4、上 4、下 4，圆角 4 DIP | 单行时高 32 DIP；多行时顶到底，与模板 `Margin="0,4,4,4"` 的拉伸一致。 |
| 清空图标 | 12 DIP，`fluent_glyph("dismiss")`，缺失时用内置 12 px SVG 叉号 | 常态 `muted`，悬停 `ink_tertiary`，按下 `ink_secondary`。 |
| 多行文本内边距 | 上 5 DIP、下 6 DIP | 模板 `TextControlThemePadding` 的纵向留白；单行由字段高度居中，不额外加内边距。 |

清空按钮在字段**可用、非只读、当前非空，且已聚焦或指针悬停**时出现（模板 `ButtonVisible` 同为「聚焦或指针进入」）；点击清空后组件重新把焦点交回原生编辑器。模板的 `DeleteButton` 宽度为 30 DIP、右外边距 4 DIP，本实现按同一组数值绘制。

## 状态矩阵

| 状态 | 文字 | 清空按钮 | 底色 / 边框 |
| --- | --- | --- | --- |
| 可用、未聚焦 | 无值用 `muted` 占位符；有值 `ink` | 省略 | 共享字段静止状态。 |
| 可用、悬停、空 | 显示占位符 | 省略 | 共享字段悬停填充。 |
| 可用、悬停、有值 | `ink`（模板 `PointerOver`；设 `foreground` 也一样） | 显示「Clear text」 | 共享字段悬停填充。 |
| 可用、聚焦、空 | 显示占位符 | 省略 | 共享字段聚焦状态。 |
| 可用、聚焦、有值 | `ink`，选中时 `on_accent` | 显示「Clear text」 | 共享字段聚焦状态。 |
| 可用、悬停且只读 | 可选择、复制，值不变 | 省略 | 共享字段悬停填充。 |
| 只读 | 可选择、复制，值不变 | 省略 | 共享字段静止 / 聚焦状态。 |
| 禁用 | `disabled_text` | 省略、不能聚焦 | 共享字段禁用状态。 |
| 多行 | 换行并滚动；内容增长时字段随之变高 | 同单行的出现条件 | 同共享字段。 |

## 无障碍与输入

- 标题非空时作为输入框的可访问名称；没有标题时退回占位符。二者都可动态变化，运行中改占位符后无障碍名称同步更新。
- 清空命中区使用 `Button` 角色，默认名称 `Clear text`，`focusable(false)`，不会成为额外 Tab 停点。
- 输入提示、焦点、文本选区、插入点与输入法组字由原生编辑器负责；`readonly` 只限制编辑，仍然可以选中并复制。
- `disabled` 同时设原生 `focusable(false)` 与 `disabled`；即使通过程序化写入有值，也不显示清空按钮。
- 字段由 `text_field` 共享聚焦环和焦点底边；聚焦进入、失焦退出与清空按钮的出现/消失都是即时状态切换。

## 已知偏差与边界

- **多行高度**：模板通过 `Height`/`MaxHeight` 约束多行字段并由内部滚动查看溢出内容；本实现让字段高度随内容增长，最小 32 DIP，由外层布局决定最终高度和是否有滚动条。需要固定高度的调用方应在外部给字段定高。
- **前景色只在静止生效**：调用方的 `Foreground` 相当于模板的 `Foreground` 属性绑定，只在 `Normal` 状态渲染；悬停、聚焦按模板换主题文字色，这是模板行为而不是偏差。若需要悬停时保持自定义颜色，当前不提供该开关。
- **字符间距**按固定点偏移近似，不修改每个字形的推进量；大字距下字形边缘可能比 WinUI 更贴近，负值同理。间距单位与 WinUI 相同（1/1000 em）。
- **拼写检查**只控制原生自动更正开关；WinUI 的红色波浪线与建议菜单不在本库范围内。
- 不提供 `AcceptsTab`、`Description`、`Header` 模板选择器、`TextChanging` / `BeforeTextChanging` 取消委托或撤销历史；写入统一由调用方在 `change` 中完成。
- 清空按钮是本库的显式按钮，不是模板里的 `Button` 子元素复制；它的位置、尺寸和配色按模板数值实现，主题为高对比度预览时随主题色变化。
- WinUI TextBox 模板没有为字段或清空按钮声明独立视觉过渡；本实现同样只使用共享字段的聚焦底边与按钮的即时状态色，减少动效下没有额外差异。本控件未在 Windows 上重新运行交互式原生探针（见[验证记录](../validation-windows.md#textbox)）。
