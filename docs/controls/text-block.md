# TextBlock

只读文本。WinUI 里这是 `Microsoft.UI.Xaml.Controls.TextBlock`，本库对应 `fluent_text_block`：一个由 NSH 原生文本节点绘制的文本块，提供 Fluent 的命名字体样式以及换行、截断、行高、字距、内边距、选择等 XAML 属性。它不进入 Tab 顺序、不接收键盘输入；需要可编辑文本时用 [TextInput](../../src/text_input.rs)，需要可点击文本时用 [HyperlinkButton](hyperlink-button.md)。

实现位于 [`src/controls/text_block.rs`](../../src/controls/text_block.rs)，独立样张是 [`showcase/src/bin/text_block.rs`](../../showcase/src/bin/text_block.rs)，Windows 探针是 [`scripts/windows/smoke_text_block.py`](../../scripts/windows/smoke_text_block.py)。

## 上游出处

| 项 | 依据 |
| --- | --- |
| 类语义、默认值与属性表（`Text`、`FontSize`、`FontWeight`、`FontFamily`、`Foreground`、`TextWrapping`、`TextTrimming`、`MaxLines`、`TextAlignment`、`LineHeight`、`CharacterSpacing`、`Padding`、`IsTextSelectionEnabled`、`SelectionHighlightColor`） | [TextBlock 类](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.textblock?view=windows-app-sdk-2.0) |
| 命名样式：`BaseTextBlockStyle` 与九个 `*TextBlockStyle` 的字号、字重、换行、截断 | [`TextBlock_themeresources.xaml`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/CommonStyles/TextBlock_themeresources.xaml) |
| 样例用例：默认、自定义斜体样式、字距／字体／字号／前景色、行高与选择 | [WinUI Gallery `TextBlockPage.xaml`](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/TextBlock/TextBlockPage.xaml) |

样式资源里 `BaseTextBlockStyle` 设置的是 `FontFamily`、`FontSize=14`、`FontWeight=SemiBold`、`TextWrapping=Wrap`、粗体字重、`TextTrimming=CharacterEllipsis`、`LineStackingStrategy=MaxHeight`、`TextLineBounds=Full`；九个命名样式在此之上覆盖字号，并把 Normal 字重写回 Caption / Body / BodyLarge。注意这是**样式**的默认值：未设置 `Style` 的裸 `TextBlock` 仍是 14 DIP Regular、不换行、不截断，和 XAML 一致。光学边距对齐 `OpticalMarginAlignment=TrimSideBearings` 只按上游表格保存在 `TextBlockStyle::trims_side_bearings` 里供对照，本库不应用它。

## 入口与参数

```rust
fluent_text_block(
    content: impl Into<Prop<SharedString>>,
    settings: TextBlockSettings,
) -> impl Element + Styled
```

`content` 是整段文本，可传 `&'static str`、`SharedString` 或 `Prop<SharedString>` / 计算值，以跟随信号。`settings` 用 `TextBlockSettings::new()` 起步，选择命名的 `TextBlockStyle`，再用链式方法覆盖单个属性。结构体字段都是公开的，`TextBlockSettings` 实现了 `Copy`，可以保存为模板反复构造元素。

### `TextBlockStyle`

| 样式 | 字号 (DIP) | 字重 | 命名样式是否换行 / 截断 |
| --- | --- | --- | --- |
| `Default` | 14 | Regular | 否 / 否（裸 `TextBlock` 默认） |
| `Caption` | 12 | Regular | 换行 / 字符省略号 |
| `Body` | 14 | Regular | 换行 / 字符省略号 |
| `BodyStrong` | 14 | Semibold | 换行 / 字符省略号 |
| `BodyLarge` | 18 | Regular | 换行 / 字符省略号 |
| `BodyLargeStrong` | 18 | Semibold | 换行 / 字符省略号 |
| `Subtitle` | 20 | Semibold | 换行 / 字符省略号 |
| `Title` | 28 | Semibold | 换行 / 字符省略号 |
| `TitleLarge` | 40 | Semibold | 换行 / 字符省略号 |
| `Display` | 68 | Semibold | 换行 / 字符省略号 |

`TextBlockStyle::font_size`、`font_weight`、`wrapping`、`trimming` 是 `const fn`，把资源值留给调用方查询；`trims_side_bearings` 只作对照。命名的样式在选择时一次确定，换样式请重建元素。

### `TextBlockSettings` 的字段与链式方法

| 字段 | 类型 | 链式方法 | 默认 | 响应式 |
| --- | --- | --- | --- | --- |
| `style` | `TextBlockStyle` | `style(..)` | `Default` | 否（重建） |
| `font_size` | `Option<Prop<f32>>` | `font_size(..)` | 样式的字号 | 是（DIP） |
| `font_weight` | `Option<FontWeight>` | `font_weight(..)`, `semibold()` | 样式的字重 | 否（重建） |
| `font_family` | `Option<Prop<SharedString>>` | `font_family(..)` | 继承（Fluent 窗口设为 `Segoe UI`） | 是 |
| `font_style` | `FontStyle` | `font_style(..)`, `italic()` | `FontStyle::Normal` | 否（重建） |
| `foreground` | `Option<Prop<AdaptiveColor>>` | `foreground(..)` | `Palette::ink`（跟随浅 / 深 / 高对比度） | 是 |
| `wrapping` | `Option<TextWrapping>` | `wrapping(..)` | 样式的换行 | 否（重建） |
| `trimming` | `Option<Prop<TextTrimming>>` | `trimming(..)` | 样式的截断 | 是 |
| `alignment` | `TextAlignment` | `alignment(..)` | `TextAlignment::Left` | 否（重建） |
| `max_lines` | `Prop<u32>` | `max_lines(..)` | `0`（不限行数，即 WinUI 的 Auto） | 是 |
| `line_height` | `Prop<f64>` | `line_height(..)` | `0`（自然行高） | 是（DIP） |
| `character_spacing` | `Prop<f64>` | `character_spacing(..)` | `0` | 是（1/1000 em） |
| `padding` | `Prop<Edges<f32>>` | `padding(..)`, `padding_all(..)` | 四边 0 | 是（DIP） |
| `selectable` | `bool` | `selectable(..)` | `false` | 否（重建） |
| `selection_color` | `Option<Prop<Hsla>>` | `selection_color(..)` | `None`（NSH 平台选择色） | 是 |

位置值的覆盖规则与 XAML 的本地值优先于样式 setter 相同：给了 `font_size`、`font_weight`、`wrapping` 或 `trimming`，就覆盖所选样式的那一项，其余项仍来自样式。`foreground` 收 `AdaptiveColor`，所以调用方给的主题颜色会随外观切换，而不是固定一个亮色。`selection_color` 对应 WinUI 的 `SelectionHighlightColor`，NSH 的选择色只接受一个具体 `Hsla`，因此它不随主题自动换色。

展开时字距按 WinUI 单位换算：`CharacterSpacing / 1000 × FontSize`（DIP）。非有限值按 0 处理。`LineHeight` 为正的有限值时才应用，`0`、负值和非有限值都回到自然行高。`max_lines` 为 `0` 表示不限。显式换行（`\n`、`\r`、`\u{2029}`）本身是行：非自动换行的块只要没有显式换行就只有一行；有显式换行时由 `max_lines` 限制显示的行数（`0` 显示全部），`NoWrap` 也一样。

```rust
use fluent_nsh::controls::{TextBlockSettings, TextBlockStyle, fluent_text_block};

let title = fluent_text_block("Account settings", TextBlockSettings::new().style(TextBlockStyle::Title));
let mono = fluent_text_block(
    "Registration succeeded",
    TextBlockSettings::new()
        .font_family(SharedString::from("Consolas"))
        .font_size(24.0)
        .italic()
        .character_spacing(200.0)
        .trimming(TextTrimming::CharacterEllipsis)
        .max_lines(2),
);
```

元素仍是普通的 `impl Element + Styled`，可以像别的元素一样加布局、`w`、`h`、tooltip 或可访问标签。

## 枚举与语义

- `TextWrapping`：`NoWrap` 不自动换行，单行超出槽位的部分按 `TextTrimming` 截断（`CharacterEllipsis` / `WordEllipsis`）或裁剪（`None` / `Clip`）；带显式换行的 `NoWrap` 文本保留各硬行并按 `max_lines` 计数，NSH 0.11.1 下超长的硬行仍可能折行（见[已知偏差](#已知偏差)）。`Wrap` 在词边界断开，词太长时在词内断开；`WrapWholeWords` 在本版本与 `Wrap` 相同（见[已知偏差](#已知偏差)）。
- `TextTrimming`：`None` 与 `Clip` 都裁剪且不加省略号；`CharacterEllipsis` 与 `WordEllipsis` 都画尾部省略号（NSH 0.11.1 按字符截，不按整词）。
- `TextAlignment`：`Left`、`Center`、`Right`、`Justify`，决定行在文本槽内的水平对齐。
- `FontStyle`：`Normal`、`Italic`。WinUI 的 `Oblique` 在 NSH 0.11.1 不可用。

所有这些枚举都是元素构造时的取值；只有 `trimming` 是 `Prop` 可以响应式替换。

## 无障碍与选择

块本身在 UI Automation 中是一个启用的 `ControlType.Text` 节点，名称就是文本内容，不可获得焦点（`focusable == false`）。它不进入 Tab 顺序，鼠标与键盘都不会把焦点移到它上面。设置了 `selectable(true)` 的块交给 NSH 的文本选择处理：按住并在文字上拖动会在文字后面画出选择高亮，松开后选择保留；选择与复制行为由 NSH 的文本选择层负责，本库不另加菜单。`selection_color` 改变的是这条高亮的颜色。本库对每个块都显式写出斜体与可选状态，因此它们不会从外层继承：`FontStyle::Normal` 会清掉祖先的斜体，`selectable(false)` 会清掉祖先的可选样式，所以可选择的父视图里可以放一个不可选择的块（NSH 的 `view().selectable(true)` 让子块共享一个可选区，样张里的分组选择示例即如此）。父容器上的 `view().selectable(true)` 仍然决定整组文本能否被一起拖动选择；`selectable(true)` 的块用 `selection_color` 指定自己的高亮色。

## 动效

TextBlock 本身没有 WinUI 模板动画，也没有状态转换：它的外观直接由属性值决定，自身没有输入或焦点状态。文本命中与选择高亮由原生文本层处理；本库不添加淡入、缩放或逐字动效。

响应式属性的变化（`content`、`font_size`、`foreground` 等）在下一次布局／绘制时直接落到新值。探针在独立样张里切换「标准文本（14 DIP 常规色）」与「展开文本（28 DIP 强调色）」，逐帧采样得到的每个样本要么是完整的旧外观，要么是完整的新外观，没有中间帧；反向收起同样如此。开启减少动效时结果相同，因此无需单独的运动分支。逐帧记录见 [Windows 验证记录](../validation-windows.md#textblock)。

## 已知偏差

- **行内排版**：只接受单段文本 `content`，未公开 WinUI 的 `Inlines` / `Run` / `Span` / `LineBreak`。需要混排样式时，请用多个 `TextBlock` 或其它容器组合。
- **`WrapWholeWords`**：NSH 0.11.1 没有单独的整词换行模式，本版本与 `Wrap` 等价：放不下的长词仍会在词内断开。
- **`WordEllipsis`**：NSH 按字符截断，`WordEllipsis` 与 `CharacterEllipsis` 表现相同（尾部省略号），不保证落在词边界。
- **`FontStyle::Oblique`**：NSH 0.11.1 只提供 Normal 与 Italic。
- **光学边距对齐**：`TextBlockStyle::trims_side_bearings()` 只是上游资源里 `OpticalMarginAlignment="TrimSideBearings"` 的记录，布局不应用它。
- **`IsTextTrimmed` / `TextTrimming` 事件**：未公开；请用 `max_lines` 与固定尺寸布局控制截断。
- **部分属性不是响应式的**：`font_weight`、`font_style`、`wrapping`、`alignment`、`style`、`selectable` 在 NSH 里是构造时样式，改值需要重建元素；响应式的是表中标「是」的字段。
- **选择高亮**：`selection_color` 是单一 `Hsla`，不会像 `AdaptiveColor` 那样在深浅色间自动切换；未设置时颜色和复制菜单由 NSH 平台选择层决定。
- **`LineStackingStrategy` / `TextLineBounds`**：没有单独公开；行高以 `LineHeight` 的数值近似，未提供 `MaxHeight` 的完整语义。
- **`NoWrap` 的硬行宽度**：NSH 0.11.1 只在单行布局里同时禁止折行并在槽位边缘截断（`nsh-core` 的 `no_wrap` 只在 `max_lines == 0` 时保留，而单行截断走 `max_lines == 1` 布局）。因此单行 `NoWrap` 文本按槽位宽度截断或裁剪；含显式换行的 `NoWrap` 文本在 `max_lines` 为正时交给 NSH 的限行布局，超过槽位宽度的硬行会按词折行而不是被截断，`max_lines == 0` 时按自然宽度排版、不在槽位边缘截断。需要严格单行截断时请勿在 `NoWrap` 文本里放显式换行。

## 验证

[独立探针](../../scripts/windows/smoke_text_block.py) 只在测试自己启动的窗口上通过窗口消息和 UIA 工作（不移动系统光标、不抢焦点、不加屏蔽关闭的样式）；它覆盖：

- 十个样式的盒高与盒宽，以及所有样例节点的 UIA 角色、启用状态、不可聚焦性；命名样式与裸样式的换行、字符省略号、裁剪、`MaxLines`（含 0 不限行）、`WrapWholeWords` 单行示例。
- `NoWrap` 的显式换行：三行文本在 `MaxLines` 不限 / 2 / 1 下分别显示 3 / 2 / 1 行，后两者以省略号收尾，且不超出 340 DIP 的列。
- 字重（Normal / Semibold / Bold 三档墨迹密度递增）、斜体、`CharacterSpacing` 宽度变化、`FontFamily`、强调色 `foreground`、内边距四边留白。
- 斜体祖先里的 `FontStyle::Normal` 恢复为正体（像素笔画斜率），同一可选视图里 `selectable(false)` 的块不被分组拖动选中。
- 选择高亮的颜色变化（拖动前后暖色像素计数与主色）。
- 左 / 中 / 右 / 两端对齐的行列分布。
- 响应式内容的展开与收起帧序列、四种外观（浅色、深色、高对比度预览、浅色减少动效）下的角色、强调色与选择高亮。

运行方式与实测结果见 [Windows 验证记录](../validation-windows.md#textblock)。

## 相关

- [TextInput](../../src/text_input.rs)：可编辑的单行文本；提交、校验、密码遮罩与选择在文本域组件里处理。
- [HyperlinkButton](hyperlink-button.md)：可点击的链接文字（导航动作不是文本语义）。
- [WinUI 样式规范](../winui-style-guide.md)：字体表、配色与令牌。
