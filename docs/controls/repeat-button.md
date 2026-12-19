# RepeatButton

按下即生效、按住则按固定节奏重复的按钮。外观与 [`Button`](button.md) 的 `Default` 外观同源——共享内边距、边框与状态填充——指针操作时，普通 `Button` 在松开时激活一次，`RepeatButton` 在按下时激活并在按住期间重复。

WinUI 里这是 `Microsoft.UI.Xaml.Controls.Primitives.RepeatButton`，本库对应 `fluent_repeat_button`。[重复按钮](../../src/controls/button/repeat.rs)复用[按钮外壳](../../src/controls/button.rs)，但单独跟踪启动重复的指针或实体按键，回归在 [`scripts/windows/smoke_repeat_button.py`](../../scripts/windows/smoke_repeat_button.py)，样例窗口是 [`showcase/src/bin/repeat_button.rs`](../../showcase/src/bin/repeat_button.rs)。

## 上游出处

| 项 | 依据 |
| --- | --- |
| 类语义（按住重复 `Click`） | [RepeatButton 类](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.primitives.repeatbutton?view=windows-app-sdk-2.0) |
| `Delay` 默认 250 毫秒 | [RepeatButton.Delay](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.primitives.repeatbutton.delay?view=windows-app-sdk-2.0) |
| `Interval` 默认 250 毫秒 | [RepeatButton.Interval](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.primitives.repeatbutton.interval?view=windows-app-sdk-2.0) |
| 官网示例用 500／100 | [Buttons：Create a repeat button](https://learn.microsoft.com/windows/apps/develop/ui/controls/buttons#create-a-repeat-button) |

两者的默认值都是 250 ms，官网示例为了手感把 `Delay` 调到 500、`Interval` 调到 100；样例窗口照抄这组数值，用来和默认值对比。

## 入口与参数

### `fluent_repeat_button`

```rust
fluent_repeat_button(
    label: impl Into<Prop<SharedString>>,
    disabled: impl Into<Prop<bool>>,
    press: impl Fn() + 'static,
) -> impl IntoElement
```

### `fluent_repeat_button_with`

```rust
fluent_repeat_button_with(
    label: impl Into<Prop<SharedString>>,
    disabled: impl Into<Prop<bool>>,
    delay_ms: u64,
    interval_ms: u64,
    press: impl Fn() + 'static,
) -> impl IntoElement
```

| 参数 | 类型 | 说明 |
| --- | --- | --- |
| `label` | `impl Into<Prop<SharedString>>` | 显示文字与可访问名称共用同一个值。 |
| `disabled` | `impl Into<Prop<bool>>` | 可传响应式值。禁用时立即取消当前的重复，并阻止指针、键盘和无障碍激活。重新启用时需要重新按下。 |
| `delay_ms` | `u64` | 第一次重复之前的等待，默认 `REPEAT_DELAY_MS`（250）。传 0 则跳过单独的延迟，按下立即激活一次，下一次在一个 `interval_ms` 后。 |
| `interval_ms` | `u64` | 两次重复之间的间隔，默认 `REPEAT_INTERVAL_MS`（250）。内部按 `max(1)` 处理，避免 0 变成忙循环。 |
| `press` | `impl Fn() + 'static` | 每次激活都调用，**包括按下时的第一次**。没有事件载荷。 |

返回值仍是 `impl IntoElement`。RepeatButton 使用带 `Button` 角色的 NSH 原生视图，在同一个节点处理焦点、重复输入和无障碍激活，不另加 Tab 停靠点。

## 计时与输入

按下立即激活一次。第一次重复在 `delay_ms` 后发生（为 0 时改等一个 `interval_ms`），之后按 `interval_ms` 重复。计时任务属于按下的那次操作；错过的节拍不会集中补报。回调本身禁用按钮时，也不会再安排下一次调用。

- **指针**：首个按下的指针启动重复。按钮内移动不改变节奏；该指针移出实际边界、松开或被系统取消即停止。移回不续播，须重新按下。
- **键盘**：聚焦后按住 Space、Return 或小键盘 Enter，使用同一套延迟和间隔。系统按键自动重复、其他键或其他指针不重启计时器；仅松开启动重复的那个键才结束键盘长按。焦点离开按钮会取消键盘重复；窗口失焦或禁用会取消所有重复。按住时使用与指针相同的 Pressed 外观。
- **无障碍**：Windows UI Automation 的 `Invoke` 调用一次回调，不启动计时任务。已禁用时不激活。参见 [WinUI RepeatButtonAutomationPeer](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.automation.peers.repeatbuttonautomationpeer?view=windows-app-sdk-2.0)。

## 已知限制

- 只实现 WinUI [默认的按下激活方式](https://github.com/microsoft/microsoft-ui-xaml/blob/42ebcfc88555763fe411695c693d74611c21b4eb/dxaml/xcp/dxaml/lib/RepeatButton_Partial.cpp)，未公开 `ClickMode`，也不在移回后恢复同一次重复。
- RepeatButton 是普通 Tab 停靠点，不参与 NSH Toolbar 的方向键焦点管理，也不会继承 Toolbar 的禁用值。嵌入 Toolbar 时，请将同一个禁用状态显式传给 RepeatButton。
- 仅在 Windows 验证本次改动；macOS、Linux 和真实触控／笔设备仍待实测。

## 验证

[独立探针](../../scripts/windows/smoke_repeat_button.py) 覆盖默认和自定节奏、盒高、指针边界和不续播、运行中切换禁用、键盘松开与失焦、多键归属，以及已启用／禁用时的 UIA Invoke。命令与结果见 [Windows 验证记录](../validation-windows.md)。

## 相关

- [Button](button.md)：外观、状态矩阵、边框与禁用样式。
- [WinUI 样式规范](../winui-style-guide.md)：按钮族的尺寸与内边距来源。
