# ContentDialog

对应 WinUI 3 的 `ContentDialog`（上游模板与代码快照 `144a053ce9cff0862b425a468cf5621a22bc598c`）：模态遮罩、居中卡片、标题与正文内容区、主操作与 Cancel 命令区，以及打开／关闭动效。源码在 [`src/dialog.rs`](../../src/dialog.rs)，无窗口回归在 [`src/dialog/tests.rs`](../../src/dialog/tests.rs)，独立样张在 [`showcase/src/bin/dialog.rs`](../../showcase/src/bin/dialog.rs)，原生探针脚本在 [`scripts/windows/smoke_dialog_specimen.py`](../../scripts/windows/smoke_dialog_specimen.py)。

## 入口与参数

```rust
fluent_dialog(
    open: Signal<bool>,
    title: &'static str,
    body: &'static str,
    primary: &'static str,
    trigger: ElementRef,
    on_confirm: impl Fn() + Clone + 'static,
) -> impl IntoElement

fluent_dialog_with_focus_return(
    open: Signal<bool>,
    title: &'static str,
    body: &'static str,
    primary: &'static str,
    trigger: ElementRef,
    on_confirm: impl Fn() + Clone + 'static,
    on_focus_return: impl Fn() + Clone + 'static,
) -> impl IntoElement
```

| 参数 | 说明 |
| --- | --- |
| `open` | 受控开合信号。设为 `false` 启动退出动效，动效结束才卸载；退出途中重新设为 `true` 从当前实时缩放与透明度反向回到打开态。 |
| `title` / `body` | 标题（20 Semibold，最多 2 行、自动换行）与正文（14 Regular，自动换行）。 |
| `primary` | 主操作标签。主操作即默认按钮：Accent 外观、居左、等宽拉伸、每次打开取得初始焦点。 |
| `trigger` | 关闭并卸载后请求回焦的元素。 |
| `on_confirm` | 主操作或 Enter 触发时执行；仅在 `open` 仍为 `true` 时执行一次，随后请求关闭。 |
| `on_focus_return` | 卸载并请求回焦 `trigger` 后调用，只表示已发出焦点请求，不代表触发器真的取得焦点；实际焦点请观察 `trigger.on_focus_in`。 |

Cancel 标签固定为 `"Cancel"`，关闭路径为 Cancel、Escape 或模态取消请求（Android 返回）；点击遮罩不关闭。

## 与官方对照后修正的偏差

本轮以分支 `ContentDialog` 对照 WinUI 模板、`ContentDialog_Partial.cpp` 与 `LayoutTransition_partial.cpp`，修正了以下不符项：

| 项目 | 修正前 | 官方与本库修正后 |
| --- | --- | --- |
| 打开缩放 | 0.85 → 1.0，250 ms `cubic-bezier(0,0,0,1)` | 1.05 → 1.0，250 ms `cubic-bezier(0,0,0,1)`，绕卡片中心缩放 |
| 关闭缩放 | 1.0 → 0.85，250 ms `cubic-bezier(0.8,0,0.78,1)` | 1.0 → 1.05，167 ms `cubic-bezier(0,0,0,1)` |
| 遮罩动效 | 250 ms 独立曲线，高对比度无透明度动画 | 与卡片共用 83 ms 线性透明度；高对比度同样淡入淡出 |
| 卡片尺寸 | 仅最小宽 320、最大宽 548，无高度范围 | 最小宽 320、最大宽 548、最小高 184、最大高 756 DIP |
| 模板分区 | 单一 `p_6` 卡片内直接放标题、正文、按钮 | 内容区与命令区分离，各 24 DIP 内边距；内容区带 `ContentDialogTopOverlay` 底色与底部 1 DIP 分隔线 |
| 标题 | 单行文本、无行数限制、无下边距 | `fluent_text_block`：20 Semibold、自动换行、最多 2 行、下边距 12 DIP |
| 按钮顺序与宽度 | Cancel 在左、主操作在右，按内容宽度靠右排列 | 主操作居左、Cancel 居右，各占 `flex_1` 等宽拉伸，间距 8 DIP |
| 初始焦点 | 每次打开聚焦 Cancel | 每次打开聚焦主操作（默认按钮）；Tab 在主操作与 Cancel 之间循环 |
| 遮罩点击 | 点击遮罩关闭弹窗 | 点击遮罩被吞掉，不关闭（官方遮罩无按压处理） |
| 退出期间 | 两个按钮响应式 `disabled = !open`，退出时灰掉 | 按钮保持可用外观，仅关闭卡片与遮罩的指针命中；退出结束才卸载 |
| 高对比度描边 | 始终 1 DIP | 常规 1 DIP、高对比度 2 DIP |
| 阴影 | `shadow_lg()`，高对比度跳过 | `theme_shadow(32 DIP)`，按官方 Elevation 32 |
| 卡片圆角裁剪 | 无 `overflow_hidden` | 圆角 8 DIP 并裁剪内容区底色与分隔线 |
| 颜色令牌 | 描边浅色 16% 黑／深色卡片描边；遮罩 40% 黑，高对比度无透明度；缺内容区令牌 | 描边 `SurfaceStrokeColorDefault` `#66757575`（浅深相同，高对比度文字色）；遮罩 `SmokeFillColorDefault` `#4D000000`，高对比度窗口色 80%；内容区 `ContentDialogTopOverlay` 与 `ContentDialogSeparatorBorderBrush`（`CardStrokeColorDefault`） |
| 退出竞态 | 关闭动画完成时仅检查 `!open` | 代号守卫：中途重开或切换减少动效后旧关闭任务不会卸载弹窗 |
| 退出中减少动效 | 不响应 | 打开或关闭途中启用减少动效立即落到逻辑终态（显示或卸载） |

## 官方动效（独立验收项）

`ContentDialogOpenCloseThemeTransition::CreateStoryboardImpl` 与模板 `DialogShowingStates` 转场共同定义：

| 阶段 | 目标 | 起始 → 结束 | 时长 | 曲线 |
| --- | --- | --- | --- | --- |
| 打开 | 卡片 `ScaleX` / `ScaleY` | 1.05 → 1.0 | 250 ms（`ControlNormalAnimationDuration`） | `cubic-bezier(0,0,0,1)`（`ControlFastOutSlowInKeySpline`） |
| 打开 | 卡片与遮罩 `Opacity` | 0 → 1 | 83 ms（`ControlFasterAnimationDuration`） | 线性 |
| 关闭 | 卡片 `ScaleX` / `ScaleY` | 1.0 → 1.05 | 167 ms（`ControlFastAnimationDuration`） | `cubic-bezier(0,0,0,1)` |
| 关闭 | 卡片与遮罩 `Opacity` | 1 → 0 | 83 ms | 线性 |
| 减少动效 | 全部 | 直接到终态 | 0 | — |

缩放原点为卡片中心 `(0.5, 0.5)`。打开时卡片与遮罩同时淡入；关闭时两者同时淡出，卡片继续放大到 1.05 后卸载。关闭期间 `pointer_events` 变为 `None`，按钮不禁用、不变灰；退出途中重开从当前实时值向 1.0 补间，不重置回 1.05/0。

无窗口回归 `motion_follows_winui_content_dialog_transition` 与 `opening_uses_winui_layout_tokens_and_motion` 断言上述常量、缓动采样、动画绑定与初始值；`closing_animates_then_unmounts_and_returns_focus` 断言关闭 167/83 ms、退出期间按钮未禁用、命中关闭与卸载后回焦；`reopening_during_exit_reverses_from_live_values` 断言中途反向；`reduced_motion_shows_and_hides_instantly` 与 `turning_reduced_motion_on_finishes_an_exit` 覆盖减少动效。

## 布局与令牌

- 根层铺满窗口，无外层边距或内边距。
- 遮罩 `SmokeLayerBackground`：铺满窗口，`ContentDialogSmokeFill`。
- 卡片 `BackgroundElement`：居中，宽 320–548、高 184–756 DIP，圆角 8，描边 1 DIP（高对比度 2），背景 `palette.canvas`（`SolidBackgroundFillColorBase`），32 DIP 阴影，`overflow_hidden`。
- 内容区：24 DIP 内边距，背景 `ContentDialogTopOverlay`（浅色不透明白、深色 `#0DFFFFFF`、高对比度透明），底边 1 DIP `ContentDialogSeparatorBorderBrush`（浅色 6% 黑、深色 10% 白、高对比度文字色）。
- 命令区：24 DIP 内边距，横向 `flex_row`，间距 8 DIP；主操作 `Accent` 与 Cancel `Default` 各 `flex_1`。
- 无障碍：模态根以标题命名；关闭态隐藏无障碍元素并关闭指针命中；遮罩对辅助技术隐藏且不可聚焦。

## 剩余偏差与未验证

- **默认按钮强调色动态切换**：官方 `DefaultButtonStates` 仅在焦点不在命令区或焦点位于默认按钮时给默认按钮应用 `AccentButtonStyle`，焦点移到 Cancel 时主操作会退回 Default 外观。本库 `fluent_button` 的外观在构造时静态确定，因此主操作始终使用 Accent。行为、几何与键盘顺序不受影响。
- **内容与按钮定制**：公开 API 只接受静态标题、正文与主操作文字，Cancel 固定为 `"Cancel"`；未实现官方 `SecondaryButton`、自定义 `Content` / `TitleTemplate`、`DefaultButton` 选择、`DialogSizingStates` 的 FullDialogSizing、`DialogBorderStates` 的 AccentColorBorder 与 `RequestedTheme` 覆盖。
- **遮罩层级**：官方运行时会创建独立烟雾层弹窗；本库把遮罩画在模态容器模板内，视觉与输入行为一致。
- **原生交互未验证**：按用户要求不占用鼠标与窗口，本轮未运行 `smoke_dialog_specimen.py` 交互式探针；该脚本已按官方行为更新预期（初始焦点 Publish、Tab 顺序、遮罩不关闭、退出不禁用、主操作居左等宽），等待后续在真实桌面复验。macOS 未运行真实窗口。
- 未与 WinUI 并排逐帧录屏对照，动效一致性由源码常量、缓动采样与无窗口动画时间线断言保证。
