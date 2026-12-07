# ComboBox

对应 WinUI 的 `ComboBox`（`ComboBox_themeresources.xaml`）。一个 32 DIP 的字段显示所选条目，点开后列表以所选行为中心、与字段重叠展开（与 WinUI 的 `GetNonPannablePopupLayout` 一致）；收起时只显示一个值。外观取值依据见[WinUI 样式规范](../winui-style-guide.md)，逐项像素证据见[Windows 验证记录](../validation-windows.md)。源码在 [`src/controls/combo_box.rs`](../../src/controls/combo_box.rs)，示例在 [`showcase/src/bin/combo_box.rs`](../../showcase/src/bin/combo_box.rs)，回归在 [`scripts/windows/smoke_combo_box_specimen.py`](../../scripts/windows/smoke_combo_box_specimen.py)。

这是**只选不可编辑**的 ComboBox。可搜索的表单选择仍是 [`src/combobox.rs`](../../src/combobox.rs) 的 `fluent_combobox`；两者名字相近，用途不同：前者复刻 WinUI 的下拉框，后者是带输入过滤的表单字段。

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
| `disabled` | `impl Into<Prop<bool>>` | 禁用时不响应悬停、按压、键盘与辅助技术。 |
| `change` | `impl Fn(SharedString) + 'static` | 选中回调，载荷是新值；组件自己不改值。 |

返回不透明元素：标题行在字段上方（14 DIP、20 DIP 行高、间距 4），字段宽度由容器决定，最小 64 DIP。

### `SelectItem`

来自 `nsh_base`，与 NSH 下拉共用；`SelectItem::new("red", "Red")`，另有 `disabled(bool)` 与 `group(SharedString)`。

## 样式默认值

| 项 | 值 | 依据 |
| --- | --- | --- |
| 字段高度 | 32 DIP | 模板 `ComboBoxMinHeight`。 |
| 字段最小宽度 | 64 DIP | 模板 `ComboBoxThemeMinWidth`。 |
| 字段圆角 | 4 DIP | `ControlCornerRadius`。 |
| 字段边框 | 1 DIP，顶 `CONTROL_EDGE`、底 `CONTROL_EDGE_STRONG` | WinUI 的 `ControlElevationBorderBrush` 是 3px 纵向渐变；NSH 每边一色，用软顶/硬底近似，深色下翻转。 |
| 字段内边距 | 左 12 DIP | 模板 `ComboBoxPadding="12,5,0,7"`；右列固定 38 DIP 放箭头。 |
| 正文 | 14 DIP，选中 `TextFillColorPrimary`，占位 `TextFillColorSecondary` | 模板继承的 `ControlContentThemeFontSize`。 |
| 箭头列 | 38 DIP，箭头 12 × 12 DIP，右侧 14 DIP | 模板 `DropDownOverlay` 宽 30（含 4 边距）与 `DropDownGlyph` 的 `12`、`Margin="0,0,14,0"`。 |
| 下拉间距 | 字段下方 4 DIP | 模板 `Popup` 紧贴字段，NSH 保留 4 DIP 视觉呼吸。 |
| 下拉行视口最大高度 | 504 DIP | 取模板 `MaxDropDownHeight`；外框的留白和边框不占行视口。 |
| 下拉圆角 | 8 DIP | `OverlayCornerRadius`。 |
| 下拉边框 | 1 DIP `flyout_edge` | 模板 `ComboBoxDropDownBorderBrush`（`SurfaceStrokeColorFlyoutBrush`）。 |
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
| 悬停 | `ControlFillColorSecondary`：浅白 80%、深白 8% | `SubtleFillColorSecondary`：浅 `#0F000000`、深 `#0BFFFFFF` |
| 按下 | `ControlFillColorTertiary`：浅白 90%、深白 3% | `SubtleFillColorTertiary`：浅 `#09000000`、深 `#0DFFFFFF` |
| 选中 | 同字段底色 | `SubtleFillColorSecondary` + 强调色 Pill，文字 `TextFillColorPrimary` |
| 选中且悬停 | 同悬停 | `SubtleFillColorTertiary`（本实现与选中同色，见已知偏差） |
| 禁用 | `ControlFillColorDisabled`，文字 `TextFillColorDisabled`，箭头同 | 透明，文字 `TextFillColorDisabled` |
| 键盘高亮 | 字段不变 | `focus:` 用 `SubtleFillColorSecondary`，指针悬停同色 |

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
- 桌面收起：选中、按 `Esc` 或点击外部时立即移除弹层，不播退场动画。
- 行按下：选中行的 Pill 在 167 ms 内纵向缩到 0.625（`ComboBoxItemScaleAnimationDuration`），`cubic-bezier(0,0,0,1)`。
- 颜色切换（字段、行、文字、箭头）都是即时，和模板里的 `DiscreteObjectKeyFrame KeyTime="0"` 一致。
- 减少动效时不播放入场裁剪或阴影淡入，列表连同阴影直接显示。

## 键盘与辅助技术

- `Tab` 聚焦字段；`Enter`、`Space`、`Alt+Down` 开合；`Down`/`Up` 打开并移动到相邻行；`Home`/`End`、`PageUp`/`PageDown` 跳转；字母数字做 typeahead；`Esc` 或点击外部关闭，焦点回到字段。
- 字段对读屏是一个 combobox：名称取 `header`，值取所选条目的标题，暴露展开状态与拥有弹层；行是 option，暴露选中与禁用。
- 选中回调只报告新值；值仍由调用方写回，读屏读到的值随 `value` 更新。

## 已知偏差

- **不可编辑**：WinUI Gallery 第三例（Font Size）是 `IsEditable=True`，输入任意 8–100 的数字并校验。本控件只选不可编辑；该例在 showcase 里换成同尺寸的选择式下拉，校验逻辑未迁移。
- 裁剪中心按固定行高计算，长列表以列表视口底部的最后一行近似 NSH 初始滚动后的位置。窗口进一步压缩视口时，裁剪中心可能与选中行略有偏差；空列表和带分组标题的列表不应用入场裁剪。
- 列表以所选行为中心，但 NSH 的弹层被夹在窗口内：当选行靠窗口顶边、所需位置会越过窗口时，NSH 把整个弹层压到窗口顶边（约 8 DIP 边距），而行位置不再随选中行上移；WinUI 则保持弹层并滚动列表内容，使选中行仍压在字段上。窗口高度不足或列表很长（如 Font Size 选到 48/72）时可见此差异。
- 下拉用 `surface` 实色，不是 `AcrylicInAppFillColorDefault` 的真实亚克力；高对比度下随主题变 `surface`。
- 字段按下时没有把边框切成 `ControlStrokeColorDefault`；WinUI 按下态的边框与静止不同，这里保留软顶硬底。
- 选中行悬停时仍是 `SubtleFillColorSecondary`，没有切到 WinUI 的 `Tertiary`；需要叠加 `selected:hover` 变体，当前样式系统不支持三元状态组合。
- 系统强调色仍是固定 `#0067C0` / `#4CC2FF`；Pill 颜色不随用户强调色变化。
- 弹层不按窗口剩余空间收缩：窗口太矮时列表会伸出窗外，WinUI 会把弹层钳制在可用高度内。specimen 用 720 × 900 的窗口避开这一点。
- 没有迁移 `DescriptionPresenter`、`HeaderTemplate`、`ItemTemplate`（条目内容固定为标题文本）、分组标题与触摸/手柄的加大内边距。
- 标题是 `&'static str`，宽度由容器决定；没有 `MaxDropDownHeight` 的 per-instance 参数。
- 可访问名称直接取 `header`；没有单独的 `AutomationProperties.Name` 覆盖。

## 验证

[独立 ComboBox 探针](../../scripts/windows/smoke_combo_box_specimen.py)覆盖：三个字段的 UIA 角色与名称、字段显示的文字随选择更新、点击展开、指针选中并回写、键盘 Down/Down/Enter 选择、Escape 关闭且不改值、颜色块像素，以及浅色、深色、高对比度、减少动效四张截图。截图落在 `target/windows-combo-box-specimen/`。环境和结果见[Windows 验证记录](../validation-windows.md)。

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
