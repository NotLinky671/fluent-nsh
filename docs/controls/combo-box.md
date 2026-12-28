# ComboBox

对应 WinUI 的 `ComboBox`（`ComboBox_themeresources.xaml`）。一个 32 DIP 的字段显示所选条目，点开后列表以所选行为中心、与字段重叠展开（与 WinUI 的 `GetNonPannablePopupLayout` 一致）；收起时只显示一个值。外观取值依据见[WinUI 样式规范](../winui-style-guide.md)，逐项像素证据见[Windows 验证记录](../validation-windows.md)。源码在 [`src/controls/combo_box.rs`](../../src/controls/combo_box.rs)，示例在 [`showcase/src/bin/combo_box.rs`](../../showcase/src/bin/combo_box.rs)，回归在 [`scripts/windows/smoke_combo_box_specimen.py`](../../scripts/windows/smoke_combo_box_specimen.py)。

这是**只选不可编辑**的 ComboBox。[只选样张](../../showcase/src/bin/combo_box.rs)使用 `fluent_nsh::controls::fluent_combo_box`，键入字符用于定位，不显示搜索文本。

若允许输入并提交自由文本，使用 [AutoSuggestBox](auto-suggest-box.md)。

## 入口与参数

### `fluent_combo_box`

```rust
fluent_combo_box(
    header: &'static str,
    placeholder: &'static str,
    items: impl Into<Prop<Vec<SelectItem>>>,
    value: impl Into<Prop<Option<SharedString>>>,
    disabled: impl Into<Prop<bool>>,
    change: impl Fn(SharedString) + 'static,
) -> impl IntoElement
```

| 参数 | 类型 | 说明 |
| --- | --- | --- |
| `header` | `&'static str` | 字段上方的标题，也是可访问名称。 |
| `placeholder` | `&'static str` | 尚未选择时字段里的提示文字，颜色用 `TextFillColorSecondary`。 |
| `items` | `impl Into<Prop<Vec<SelectItem>>>` | 条目：`SelectItem::new(value, title)`，值稳定、标题显示。 |
| `value` | `impl Into<Prop<Option<SharedString>>>` | 当前值，由调用方持有；`None` 显示占位文字。 |
| `disabled` | `impl Into<Prop<bool>>` | 禁用时阻止打开和选择。运行中禁用会立即收起已展开的列表，保留原值。 |
| `change` | `impl Fn(SharedString) + 'static` | 选中回调，载荷是新值；组件自己不改值。 |

返回不透明元素：标题行在字段上方（14 DIP、20 DIP 行高、间距 4），字段宽度由容器决定，最小 64 DIP。

### `SelectItem`

来自 `nsh_base`，与 NSH 下拉共用；`SelectItem::new("red", "Red")`，另有 `disabled(bool)` 与 `group(SharedString)`。

## 样式默认值

| 项 | 值 | 依据 |
| --- | --- | --- |
| 字段高度 | 32 DIP | 模板 `ComboBoxMinHeight`。 |
| 字段文字 | 14 DIP 字号、20 DIP 行高 | 选中值和占位符沿用标题行高，为 `g`、`p`、`y` 等字母在基线以下的部分留出空间。单行超宽时仍在末尾省略。 |
| 字段最小宽度 | 64 DIP | 模板 `ComboBoxThemeMinWidth`。 |
| 字段圆角 | 4 DIP | `ControlCornerRadius`。 |
| 字段边框 | 1 DIP，顶 `CONTROL_EDGE`、底 `CONTROL_EDGE_STRONG` | WinUI 的 `ControlElevationBorderBrush` 是 3px 纵向渐变；NSH 每边一色，用软顶/硬底近似，深色下翻转。 |
| 字段内边距 | 左 12 DIP | 模板 `ComboBoxPadding="12,5,0,7"`；右列固定 38 DIP 放箭头。 |
| 正文 | 14 DIP，选中 `TextFillColorPrimary`，占位 `TextFillColorSecondary` | 模板继承的 `ControlContentThemeFontSize`。 |
| 箭头列 | 38 DIP，箭头 12 × 12 DIP，右侧 14 DIP | 模板 `DropDownOverlay` 宽 30（含 4 边距）与 `DropDownGlyph` 的 `12`、`Margin="0,0,14,0"`。 |
| 下拉位置 | 有选中项时将实际选中行对齐字段；其余情况从距字段 4 DIP 的一侧打开 | NSH 使用实际排版后的行位置，包括分组标题，并把弹层限制在窗口内。 |
| 下拉行视口最大高度 | 504 DIP，桌面窗口更矮时缩小 | 取模板 `MaxDropDownHeight`；外框的留白和边框不占行视口，超出行视口的条目可滚动。 |
| 下拉圆角 | 8 DIP | `OverlayCornerRadius`。 |
| 下拉边框 | 四边各 1 DIP，浅色 `#E5E5E5`，深色 `#1A1A1A`，高对比度取主题前景色 | `ComboBoxDropdownBorderThickness` 为 1。模板用 `SurfaceStrokeColorFlyoutBrush`（浅色 `#0F000000`、深色 `#33000000`）和 `InnerBorderEdge`。NSH 在面板填充上绘制边框，因此使用描边在默认窗口底色上的预合成色。 |
| 下拉内边距 | 上下 4 DIP，左右 0 | 模板 `ComboBoxDropdownContentMargin="0,4"`；本实现放在滚动视口外，选项放得下时不因留白产生滚动条。 |
| 行外边距 | 水平 5 DIP、垂直 2 DIP | 模板 `ComboBoxItem` 的 `Margin="5,2,5,2"`。 |
| 行内边距 | 11, 5, 11, 7 DIP | `ComboBoxItemThemePadding`。 |
| 行圆角 | 3 DIP | `ComboBoxItemCornerRadius`。 |
| 行高度 | 32 DIP | 内容行由模板内边距与 14 DIP 文字撑到 32 DIP。 |
| 选中 Pill | 3 × 16 DIP，圆角 1.5，左 1、上 8 | `ComboBoxItemPillWidth` / `ComboBoxItemPillHeight` / `ComboBoxItemPillCornerRadius`。 |
| 焦点环 | 外 2 DIP，距字段 4 DIP，圆角 7 DIP，颜色 `focus` | 模板 `HighlightBackground` 的 `Margin="-4"`、`BorderThickness="2"`、`CornerRadius="7"`。 |

## 状态矩阵

浅色按页面 `#F3F3F3`、深色按 `#202020` 合成。

| 状态 | 字段 | 行 |
| --- | --- | --- |
| 静止 | `ControlFillColorDefault`：浅白 70% 叠底、深白 6% | 透明 |
| 悬停 | `ControlFillColorSecondary`：浅白 80%、深白 8% | 指针所在行用 `SubtleFillColorSecondary`（浅 `#0F000000`、深 `#0BFFFFFF`），高对比度用系统 `Highlight` / `HighlightText`。移出时清除悬停底色，保留选中样式 |
| 按下 | `ControlFillColorTertiary`：浅白 90%、深白 3% | `SubtleFillColorTertiary`：浅 `#09000000`、深 `#0DFFFFFF` |
| 选中 | 同字段底色 | `SubtleFillColorSecondary` + 强调色 Pill，文字 `TextFillColorPrimary` |
| 选中且悬停 | 同悬停 | `SubtleFillColorTertiary`（本实现与选中同色，见已知偏差） |
| 禁用 | `ControlFillColorDisabled`，文字 `TextFillColorDisabled`，箭头同 | 透明，文字 `TextFillColorDisabled` |
| 键盘高亮 | 字段不变 | 常规主题用 `SubtleFillColorSecondary`；高对比度用系统 `Highlight` / `HighlightText`，高亮行上的选中 Pill 同样用 `HighlightText` |

摘要：字段只切换填充与文字/箭头颜色，边框在静止、悬停、键盘焦点时保持软顶硬底；按下时 WinUI 把边框换成 `ControlStrokeColorDefault`，本实现仍保留两端边框（见已知偏差）。

## 边框

| 状态 | 顶边 | 底边 | 箭头 |
| --- | --- | --- | --- |
| 静止 / 悬停 | `CONTROL_EDGE`（浅 `#DEDEDE`、深 `#303030`） | `CONTROL_EDGE_STRONG`（浅 `#B6B6B6`、深 `#353535`） | `TextFillColorSecondary` |
| 按下 | 同静止 | 同静止 | `TextFillColorSecondary` |
| 禁用 | `CONTROL_EDGE` 与 `CONTROL_EDGE_STRONG` 不变，填充变暗 | 同左 | `TextFillColorDisabled` |
| 高对比度 | `ink` | `ink` | `ButtonText` |

## 动画

- 桌面展开：按 WinUI [SplitOpenThemeAnimation 的实现](https://github.com/microsoft/microsoft-ui-xaml/blob/main/dxaml/xcp/dxaml/lib/ThemeAnimations.cpp#L596-L683)，第一帧已经露出一段不透明的列表，不是从零高度开始。以选中行中心（未选时为首行）为轴，初始裁剪高度取弹层高度的一半，轴靠边时放大。接着上下裁剪边以**相同速度**向外展开，使用官方的 [250 ms 展开时长](https://github.com/microsoft/microsoft-ui-xaml/blob/main/dxaml/xcp/dxaml/lib/SplitOpenThemeAnimation_Partial.h#L16-L17)和 `cubic-bezier(0,0,0,1)`；行本身不移动、不淡入。裁剪只展开到弹层边缘，不额外计算阴影范围；展开完毕时移除裁剪，阴影再用 160 ms 从透明平滑淡入；只改变阴影的透明度，列表保持不透明，阴影的大小和位置不变（高对比度不绘制阴影）。
- Windows 常规主题从首帧就为最终阴影预留空间。NSH 计算原生弹窗边界时会忽略完全透明的阴影，因此在裁剪阶段和淡入起点把阴影的 8 位 alpha 下限设为 1，避免淡入时弹窗突然移动、变大。高对比度仍不绘制阴影。
- 桌面收起：确认选择、按 `Esc` 或点击外部后立即移除弹层，不播退场动画。
- 桌面按住已选行：按 WinUI [ComboBoxItem 的 `SelectedPressed` 状态](https://github.com/microsoft/microsoft-ui-xaml/blob/main/controls/dev/ComboBox/ComboBox_themeresources.xaml)，选中条以自身中心为轴，在 167 ms 内用 `cubic-bezier(0,0,0,1)` 将高度从 16 DIP 缩到 10 DIP，宽度保持 3 DIP。移出该行或取消按压时恢复，在该行松手确认后收起列表。
- 颜色切换（字段、行、文字、箭头）都是即时，和模板里的 `DiscreteObjectKeyFrame KeyTime="0"` 一致。
- 减少动效时，列表连同阴影直接显示，按压选中条也直接切换高度。系统在入场途中切换为减少动效时，正在播放的展开或阴影过渡立即完成。

## 键盘与辅助技术

- `Tab` 聚焦字段。`Enter`、`Space`、`Down` 或 `Up` 可打开列表，`Alt+Down` 可开合。展开时用方向键移动高亮，`Home`/`End`、`PageUp`/`PageDown` 跳转，字母数字按标题查找。
- 展开时用 `Enter` 或 `Space` 确认高亮项。无选中项时指针打开的列表要先移动高亮。`Esc` 取消并把焦点还给字段，点击外部也可关闭列表。
- 字段对读屏是一个 combobox，名称取 `header`，暴露展开状态与拥有弹层。行是 option，暴露选中与禁用。字段展开时变为禁用会立即关闭，保留调用方所持有的值。

## 已知偏差

- **不可编辑**：WinUI Gallery 第三例（Font Size）是 `IsEditable=True`，输入任意 8–100 的数字并校验。本控件只选不可编辑；该例在 showcase 里换成同尺寸的选择式下拉，校验逻辑未迁移。
- 裁剪中心按固定行高和视口估算，长列表以视口底部近似初始滚动后选中行的位置。空列表和带分组标题的列表直接显示。
- 当弹层需贴着窗口边缘才能完整显示时，NSH 优先把弹层限制在窗口内，选中行可能无法与字段完全对齐。虚拟列表滚到选中行移出渲染范围时，NSH 暂时恢复到字段一侧的布局。
- 下拉用 `surface` 实色，不是 `AcrylicInAppFillColorDefault` 的真实亚克力；高对比度下随主题变 `surface`。
- 字段按下时没有把边框切成 `ControlStrokeColorDefault`；WinUI 按下态的边框与静止不同，这里保留软顶硬底。
- 选中行悬停时仍是 `SubtleFillColorSecondary`，没有切到 WinUI 的 `Tertiary`；需要叠加 `selected:hover` 变体，当前样式系统不支持三元状态组合。
- 系统强调色仍是固定 `#0067C0` / `#4CC2FF`；Pill 颜色不随用户强调色变化。
- 桌面用指针选择其他行时，NSH 仍在按下时提交；已选行在释放时确认，以显示按压动画。
- 没有迁移 `DescriptionPresenter`、`HeaderTemplate`、`ItemTemplate`（条目内容固定为标题文本）与触摸/手柄的加大内边距。分组标题沿用 NSH。
- 标题是 `&'static str`，宽度由容器决定；没有 `MaxDropDownHeight` 的 per-instance 参数。
- 可访问名称直接取 `header`；没有单独的 `AutomationProperties.Name` 覆盖。

## 验证

浅色样张打开 Colors 时，探针从原生弹窗首次可见开始检查窗口句柄和四边坐标，直到列表外侧的阴影像素变暗。这样能发现仅检查最终布局会漏掉的[展开闪烁](../validation-windows.md#combo-popup-bounds)。

[独立 ComboBox 探针](../../scripts/windows/smoke_combo_box_specimen.py)检查三个字段的 UIA 角色、选中项对齐和回写、颜色块像素、已选行按住时选中条同心缩短、拖出时恢复、松手确认、鼠标移出后清除悬停、指针和方向键切换高亮、Enter 选择、Escape 与 Alt+Down 收起、高对比度键盘高亮，以及常规窗口无需滚动和短窗口可滚到并选中末项。探针在浅色、深色、高对比度和减少动效下检查弹层四条直边的描边像素并保存截图。环境和结果见 [Windows 验证记录](../validation-windows.md)。

## 用法

```rust
// 调用方持有值；组件只报告新值
let chosen = signal(Some(SharedString::from("Blue")));
let items = vec![
    SelectItem::new("Blue", "Blue"),
    SelectItem::new("Green", "Green"),
    SelectItem::new("Red", "Red"),
    SelectItem::new("Yellow", "Yellow"),
];
view().w(px(200.0)).child(fluent_combo_box(
    "Colors",
    "Pick a color",
    items,
    chosen,
    false,
    move |choice| chosen.set(Some(choice)),
));

// 禁用
fluent_combo_box("Colors", "Pick a color", items, chosen, true, |_| {});
```
