# AutoSuggestBox

对应 WinUI 的 `AutoSuggestBox`（`AutoSuggestBox_themeresources.xaml`）。一个 32 DIP 的可编辑字段，用户输入时在字段下方列出建议；选中建议、按 Enter 或点查询按钮时报告结果。字段外观沿用 TextBox 的 Fluent 样式，建议列表沿用 flyout 的圆角、边框与阴影。外观取值依据见[WinUI 样式规范](../winui-style-guide.md)，逐项像素证据见[Windows 验证记录](../validation-windows.md)。源码在 [`src/controls/auto_suggest_box.rs`](../../src/controls/auto_suggest_box.rs)，示例在 [`showcase/src/bin/auto_suggest_box.rs`](../../showcase/src/bin/auto_suggest_box.rs)。

这是一个**可编辑**的自动建议字段：文本由调用方持有，过滤也由调用方完成。只选不可编辑的下拉见 [`src/controls/combo_box.rs`](../../src/controls/combo_box.rs) 的 `fluent_combo_box`；带输入过滤但不提交自由文本的表单字段见 [`src/combobox.rs`](../../src/combobox.rs) 的 `fluent_combobox`。

## 入口与参数

### `fluent_auto_suggest_box`

```rust
fluent_auto_suggest_box(
    text: Signal<String>,
    suggestions: impl Into<Prop<Vec<AutoSuggestItem>>>,
    options: AutoSuggestBoxOptions,
    on_text_change: impl Fn(SharedString) + 'static,
    on_suggestion_chosen: impl Fn(SharedString) + 'static,
    on_query_submitted: impl Fn(AutoSuggestSubmission) + 'static,
) -> impl IntoElement
```

| 参数 | 类型 | 说明 |
| --- | --- | --- |

| `text` | `Signal<String>` | 当前文本，由调用方持有；组件在选中建议、清空、按 Enter 时写回。 |
| `suggestions` | `impl Into<Prop<Vec<AutoSuggestItem>>>` | 当前要显示的建议。过滤、排序和“无结果”占位都由调用方决定。 |
| `options` | `AutoSuggestBoxOptions` | `header`（字段上方的标题，也是可访问名称；空字符串表示不显示标题）、`placeholder`（空文本时的提示文字，`header` 为空时同时作为可访问名称）、`query_icon`（`None` 时不显示查询按钮）与 `disabled`。 |
| `on_text_change` | `impl Fn(SharedString) + 'static` | 用户编辑文本时回调，载荷是新文本；调用方在这里重新计算 `suggestions`。 |
| `on_suggestion_chosen` | `impl Fn(SharedString) + 'static` | 高亮或选中建议时回调，载荷是建议的 `text`。 |
| `on_query_submitted` | `impl Fn(AutoSuggestSubmission) + 'static` | 按 Enter、点查询按钮或激活建议时回调。点击建议或用 Enter 确认高亮建议时，`chosen` 为该建议。直接提交当前输入时，`chosen` 为 `None`。 |

返回不透明元素：标题行在字段上方（14 DIP、20 DIP 行高、间距 8），字段宽度由容器决定，最小 64 DIP。

### `AutoSuggestItem`

```rust
AutoSuggestItem::new("Birman")
    .with_description("A pointed cat with white gloves")
    .with_icon(icon)
    .disabled(true)
```

`text` 是显示文本与回调载荷。渲染行按文本及同名项的出现顺序区分；`description` 是第二行小字，存在时行高从 32 DIP 变为 44 DIP；`icon` 是 20 DIP 的前置图标；`disabled` 的行不可高亮、不可点击。示例用 `disabled(true)` 表示 WinUI 的 `"No results found"` 条目。

### `AutoSuggestSubmission`

`text` 是提交时的输入；`chosen` 是当前高亮的建议（若有）。WinUI 的 `QuerySubmitted` 在“无选中项”与“有选中项”两条路径上都触发，本控件保持同一语义。

## 样式默认值

| 项 | 值 | 依据 |
| --- | --- | --- |
| 字段高度 | 32 DIP | `TextControlThemeMinHeight`。 |
| 字段最小宽度 | 64 DIP | `TextControlThemeMinWidth`。 |
| 字段圆角 | 4 DIP | `ControlCornerRadius`。 |
| 字段边框 | 1 DIP：顶／左右 `CONTROL_EDGE`，底 `CONTROL_EDGE_STRONG` | `TextControlBorderThemeThickness=1`；`TextControlElevationBorderBrush` 的渐变让底边比其它三边深。 |
| 字段内边距 | 左 10 DIP，右预留清除按钮 32 DIP 和外侧 4 DIP。有查询按钮时再预留 34 DIP | 模板 `TextControlThemePadding=10,5,6,6` 的左值、按钮列宽及查询按钮的 2 DIP 左外边距。 |
| 正文 | 14 DIP，常规 `ink`，占位 `muted`，禁用 `disabled_text` | `ControlContentThemeFontSize`。 |
| 建议列表宽度 | 与字段等宽 | 模板 `ListView` 随 `Popup` 伸展到字段宽度。 |
| 建议列表位置 | 紧贴字段下方（0 DIP），距窗口安全区 8 DIP | 模板把 `Popup` 对齐到 TextBox 的 `ContentElement` 底边；空间不足时 NSH 自动翻到上方并限制在窗口内。 |
| 连体圆角 | 打开时字段底角与列表顶角为直角，关闭后字段恢复 4 DIP、列表恢复 8 DIP | `AutoSuggestBoxHelper.KeepInteriorCornersSquare="true"`；两侧内部角切平，使字段与列表连成一体。 |
| 建议列表圆角 | 8 DIP | `OverlayCornerRadius`。 |
| 建议列表边框 | 1 DIP，`flyout_edge` | 模板 `AutoSuggestBoxSuggestionsListBorderBrush`（`SurfaceStrokeColorFlyoutBrush`）。 |
| 建议列表填充 | `surface` 实色 | 模板用 `AcrylicBackgroundFillColorDefaultBrush`；本实现用实色近似（见已知偏差）。 |
| 建议列表阴影 | 32 DIP 模糊、随主题 | 模板 `Popup` 的 `ThemeShadow`。 |
| 建议列表内边距 | 上下 2 DIP | 模板 `AutoSuggestListPadding` 的纵向留白；水平留白由行内边距承担。 |
| 建议列表最大高度 | 374 DIP，窗口更矮时缩小 | `AutoSuggestListMaxHeight`；超出的条目可滚动。 |
| 行高度 | 32 DIP，有描述时 44 DIP | 模板 `ListViewItem` 的最小高度与两行内容。 |
| 行内边距 | 左右 12 DIP | 模板 `AutoSuggestListPadding` 与列表项内边距。 |
| 行圆角 | 3 DIP | 列表项 `CornerRadius`。 |
| 选中 Pill | 3 × 16 DIP，圆角 1.5，左 1、上 8 | 与 ComboBox 的选中条一致，用于标出键盘高亮；出现和消失时纵向缩放 167 ms，按住该行时缩到 0.625 倍高（10 DIP），宽度不变。 |
| 查询按钮 | 命中区域 32 × 28 DIP，距字段右边 4 DIP，图标 12 DIP。悬停和按下的底板左右各内缩 1 DIP、上下各内缩 3 DIP，圆角 4 DIP | `QueryButton` 的左外边距为 2 DIP，底板取 `AutoSuggestBoxInnerButtonMargin="1,3"`。 |
| 清空按钮 | 命中区域 32 × 32 DIP，位于查询按钮左侧，无查询按钮时距字段右边 4 DIP。底板上下各内缩 4 DIP，圆角 4 DIP | `DeleteButton` 宽 32 DIP，底板取 `AutoSuggestBoxDeleteButtonMargin="0,4"`。 |
| 聚焦底边 | 2 DIP，颜色 `focus` | `TextControlBorderThemeThicknessFocused=1,1,1,2`，`TextControlBorderBrushFocused` 是强调色渐变。 |

## 状态矩阵

浅色按页面 `#F3F3F3`、深色按 `#202020` 合成。

| 状态 | 字段 | 建议行 |
| --- | --- | --- |
| 静止 | `control_fill`，顶／左右 `CONTROL_EDGE`，底 `CONTROL_EDGE_STRONG` | 透明，文字 `ink` |
| 悬停 | 字段不变 | 指针所在行 `subtle_fill_hover` |
| 焦点 | `surface`，左右与顶边不变，底边 2 DIP `focus` | 键盘高亮行 `subtle_fill_hover` + 强调色 Pill |
| 按下 | 字段不变 | 行 `subtle_fill_pressed`（由 NSH 的 hover/press 链叠加）；已高亮行的 Pill 纵向缩到 0.625 |
| 禁用 | `control_fill_disabled`，文字 `disabled_text`，四边 `CONTROL_EDGE`，按钮不响应 | 控件禁用时收起列表。单独禁用的建议行仍可显示，且不可高亮或点击。 |
| 高对比度 | 四边 `ink`，底边聚焦时 2 DIP | 高亮行使用主题前景/背景 |

摘要：字段只切换边框颜色与填充；建议行的悬停与键盘高亮共用 `subtle_fill_hover`，选中条只在高亮时完全展开，高亮移走时缩回，按住已高亮的行时缩到 0.625，与 ComboBox 的按压参数一致。

## 边框

| 状态 | 顶边 | 底边 | 左右 | 按钮 |
| --- | --- | --- | --- | --- |
| 静止 / 悬停 | `CONTROL_EDGE` | `CONTROL_EDGE_STRONG`，1 DIP | `CONTROL_EDGE` | 图标 `muted`，底板静止透明、悬停 `subtle_fill_hover`、按下 `subtle_fill_pressed` |
| 焦点 | `CONTROL_EDGE` | `focus`，2 DIP | `CONTROL_EDGE` | 同上 |
| 禁用 | `CONTROL_EDGE` | `CONTROL_EDGE` | `CONTROL_EDGE` | `disabled_text`，不响应 |
| 高对比度 | `ink` | `ink`（聚焦 2 DIP） | `ink` | 主题前景色 |

## 动画

- 建议列表没有 WinUI `SplitOpenThemeAnimation` 式的展开动画：模板里的 `Popup` 直接出现，本实现同样即时显示与收起。
- 字段边框、填充、文字和按钮颜色即时切换；行的悬停底色即时出现。
- 选中 Pill 的纵向缩放有动画：高亮移入时从 0 长到 16 DIP，移出时缩回 0，时长 167 ms（`ControlFastAnimationDuration`），缓动 `ControlFastOutSlowInKeySpline` 的 `cubic-bezier(0,0,0,1)`。一直按住 Down/Up 时，每一步旧条缩回、新条长出，因此会看到连续的收缩。
- 鼠标/触摸按住已高亮的行时，Pill 以同一时长从 16 DIP 纵向缩到 10 DIP（`ComboBoxItemPillMinScale=0.625`），宽度保持 3 DIP；松手后恢复并按选择处理。与 ComboBox 共用[选中条尺寸、按压比例和时长](../../src/controls/selection_pill.rs)，不共享高亮状态。
- 建议列表的滚动是 NSH 的原生滚动，不额外做淡入或位移。
- 减少动效时 Pill 的时长为 0，即时切换；系统滚动条的淡出由 NSH 处理。

## 键盘与辅助技术

- `Tab` 聚焦字段；字段本身是文本框，读屏名称为 `header`（为空时用 `placeholder`）。
- 输入文本后列表自动展开（由调用方在 `on_text_change` 中提供非空建议）。`Down`/`Up` 在列表关闭时先展开，然后高亮第一条/最后一条可用的建议；继续按方向键在可用建议间循环，跳过 `disabled` 行。
- 高亮建议时会把建议文本写回字段并触发 `on_suggestion_chosen`，与 WinUI 的 `SuggestionChosen` 行为一致。高亮项超出可视区域时，列表会滚动到最近边缘，使当前项保持可见（循环回第一项时同样滚回顶部）。
- `Enter` 确认高亮建议，点击建议行确认对应建议。两种方式都会关闭列表并触发 `on_query_submitted`，`chosen` 为确认的建议。没有高亮时按 `Enter`，或点击查询按钮，提交当前文字，`chosen` 为 `None`。
- 建议重新排序时保留高亮。同名建议按列表中出现的顺序区分。高亮建议被移除或禁用时清除高亮，随后按 `Enter` 提交当前文字。图标、说明及禁用状态随建议更新。
- `Esc`、点击外部、焦点移到其他控件、控件禁用或建议清空都会收起列表。方向键导航只在输入字段聚焦且可用时生效。
- 查询按钮与清空按钮的可访问名称分别是 “Submit query” 与 “Clear text”；两者都不进入 Tab 序列，避免与文本编辑争夺焦点。
- 指针按在已高亮的建议行上时 Pill 纵向缩到 0.625；松开即选择该行，点击外部则关闭。
- 建议列表是 `List`，行是 `Menuitem`，行上暴露 `selected`（键盘高亮）与 `disabled`。

## 已知偏差

- **过滤在调用方**：WinUI 的 `ItemsSource` 由应用在 `TextChanged` 中设置，本控件同样只渲染 `suggestions`，不内置匹配算法；示例按空格分词、全部命中子串，复刻 Gallery 的两个案例。
- **没有 UserInput 判定**：NSH 的 `on_change` 不区分用户输入与程序写入。组件用“期望文本”守卫自己的写回，避免选中建议时再次触发 `on_text_change`；如果调用方在组件外改写 `text`，不会自动重算建议。
- **没有 `Alt+Down`**：只绑定了无修饰键的 `Down`/`Up`；`Down` 已可直接展开列表。
- **没有 `Home`/`End`/`PageUp`/`PageDown` 与字母查找**：列表导航只有上下方向键和循环。
- **方向键即选中**：WinUI 第一次按 `Down` 只展开列表、不改变文本；本实现同时高亮第一条并写回文本，减少一次按键但行为更主动。
- **列表用实色而非亚克力**：模板的 `AcrylicBackgroundFillColorDefaultBrush` 在 NSH 里没有对应的实时亚克力层；本实现用 `surface` 实色，高对比度随主题变 `surface`。
- **没有展开/收起动画**：模板的 `Popup` 本身也没有主题动画，这里保持即时。
- **建议项只支持文本、描述和图标**：没有 `ItemTemplate` 的任意内容；`description` 是第二行纯文本，`icon` 是单色 SVG。
- **没有 `MaxSuggestions`、`TextMemberPath`、`UpdateTextOnSelect`、`IsSuggestionListOpen` 等 WinUI 属性**：文本回写与展开状态由本控件固定，调用方通过回调接管结果。
- **查询图标是调用方给的 `ImageSrc`**：示例用 `icons::icon_variant("search", 12, Regular, None)`；没有内置的 `QueryIcon` 枚举，也没有 `AnimatedIcon` 的指针/按下状态。
- **标题是 `&'static str`**：没有单独的 `AutomationProperties.Name` 覆盖，也没有标题模板。
- **没有触摸/手柄的加大行高**：行高固定 32/44 DIP。

## 验证

构建与单元测试：

```powershell
cargo test -p fluent-nsh --lib
cargo build -p fluent-nsh-showcase --bin auto_suggest_box
```

单元测试在 [`src/controls/auto_suggest_box.rs`](../../src/controls/auto_suggest_box.rs) 末尾，覆盖方向键在可用建议间的环绕与全部禁用时返回 `None`。可见行为需要在 Windows 上用 showcase 的 AutoSuggestBox 页面核对：两个案例的字段尺寸、建议列表宽度与位置、悬停/键盘高亮、`Esc` 与点击外部关闭、Enter 提交、查询按钮提交、清空按钮，以及浅色/深色/高对比度/减少动效下的边框与阴影。结果记录在 [Windows 验证记录](../validation-windows.md)。

## 用法

```rust
// 调用方持有文本与建议；组件只报告编辑、选择和提交
let query = signal(String::new());
let suggestions = signal(Vec::new());
view().w(px(300.0)).child(fluent_auto_suggest_box(
    query,
    suggestions,
    AutoSuggestBoxOptions::new("", "Type a cat breed"),
    move |text| suggestions.set(filter_cats(&text)),
    move |chosen| println!("chosen {chosen}"),
    |submission| println!("submitted {:?}", submission.chosen),
));

// 带查询按钮：点按钮或按 Enter（未高亮建议时）触发 on_query_submitted
fluent_auto_suggest_box(
    query,
    suggestions,
    AutoSuggestBoxOptions {
        query_icon: icons::icon_variant("search", 12, IconStyle::Regular, None)
            .and_then(|icon| icon.svg_markup().ok())
            .map(|markup| ImageSrc::svg_markup(&markup)),
        disabled: false.into(),
        ..AutoSuggestBoxOptions::new("Search", "Type a control name")
    },
    move |text| suggestions.set(filter_controls(&text)),
    |_| {},
    move |submission| open_control(submission.text),
);
```
