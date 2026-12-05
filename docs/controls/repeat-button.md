# RepeatButton

按下即生效、按住则按固定节奏重复的按钮。外观与 [`Button`](button.md) 的 `Default` 外观同源——同一个 `button_shell`、同一套内边距、边框与状态填充——差异全在行为：`Button` 在松开时激活一次，`RepeatButton` 在按下时激活一次并在按住期间继续激活。

WinUI 里这是 `Microsoft.UI.Xaml.Controls.Primitives.RepeatButton`，本库对应 `fluent_repeat_button`。源码在 [`src/controls.rs`](../../src/controls.rs)，回归在 [`scripts/windows/smoke_repeat_button.py`](../../scripts/windows/smoke_repeat_button.py)，样例窗口是 [`showcase/src/bin/repeat_button.rs`](../../showcase/src/bin/repeat_button.rs)。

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
| `disabled` | `impl Into<Prop<bool>>` | 可传响应式值。禁用时按钮不再响应指针，键盘路径也会直接忽略。 |
| `delay_ms` | `u64` | 第一次重复之前的等待，默认 `REPEAT_DELAY_MS`（250）。传 0 表示按下后立即进入重复节奏。 |
| `interval_ms` | `u64` | 两次重复之间的间隔，默认 `REPEAT_INTERVAL_MS`（250）。内部按 `max(1)` 处理，避免 0 变成忙循环。 |
| `press` | `impl Fn() + 'static` | 每次激活都调用，**包括按下时的第一次**。没有事件载荷。 |

返回值是 `impl IntoElement` 而不是 `nsh_base::ButtonElement`：键盘监听挂在外层包装视图上（见[已知偏差](#已知偏差)），内部按钮不再直接暴露。

## 计时

| 时刻 | 事件 |
| --- | --- |
| 按下 | 立即激活一次 |
| 按下 + `delay_ms` | 第二次激活，随后每隔 `interval_ms` 一次 |
| 松开 / 指针移出 / 被禁用 | 立刻停止，不再补报 |

默认 250／250 时，按住 1 秒的激活次数是 1 + ⌊1000 / 250⌋ = 5 次。`Delay` 到点的那一拍先激活一次，再把计时器切成 `Interval`——这与 WinUI 的 `ButtonBase::OnTimeout` 顺序一致；若直接在 `Delay` 里起 `Interval`，第二次激活会被推到 500 ms。停止靠取消两级计时器实现：`Delay` 与 `Interval` 各持一个句柄，每次重新开始前都先 `replace(None)` 再 `cancel()`，所以连续快速点击不会留下叠加的计时器。

## 交互与无障碍

- 指针：`Press` 在按下帧触发，`Release` 在抬起帧停止；指针移出按钮边界同样停止。
- 键盘：聚焦后按住 Space 或 Return 开始重复，松开停止。系统级按键自动重复（`KeyEvent.repeat`）不会重启计时器，因此长按不会把节奏打乱成每帧一次。
- 窗口焦点：点击按钮后焦点停在按钮上，Space 立即可用；包装层没有新增 Tab 停靠点，`Tab` 顺序与普通按钮相同。
- 无障碍：底层按钮暴露 `Button` 角色和名称，探针按角色与名称定位到它；辅助技术的 `Invoke` 路径没有单独验证。

## 已知偏差

- **基类按钮不处理键盘**。`nsh_base::ButtonElement` 只提供 `on_press`、`on_press_down`、`on_press_up`，没有键盘方法，所以单独用 `fluent_button` 时 Space／Return 不触发；本库把 `on_key_down`／`on_key_up` 挂在外面包一层 `view()` 上，靠键事件从聚焦元素冒泡到祖先生效。代价是返回类型变成 `impl IntoElement`。
- **没有 `ClickMode`**。XAML 的 `RepeatButton` 固定按 Press 语义，本库同样固定，不提供 Click／Hover 变体。
- **移出后再移回不恢复重复**。XAML 用 `IsPressed && IsPointerOver` 判定，指针移回按钮内会继续重复；本库在移出时停止，移回时没有重新开始，需要松开再按。
- **键盘重复与系统节奏无关**。XAML 的 `ButtonBase` 自带键盘计时器；本库用同一套 `Delay`／`Interval`，长按 Space 的第一次重复时间与鼠标一致。
- 只在 Windows 上验证过。macOS 与 Linux 的键名（`event.key` 的 `" "`／`"Enter"`）和移出事件没有实测。
- 高对比度沿用 `Button` 的规则，没有单独取样。

## 验证

[独立探针](../../scripts/windows/smoke_repeat_button.py) 在真实窗口上跑 11 项检查：

| 检查 | 断言 |
| --- | --- |
| `roles` | 四个按钮都以 `Button` 角色出现在 UIA 树里 |
| `box` | 盒高 32 DIP（±1） |
| `press-on-down` | 按住 80 ms 后计数已是 1，证明第一次激活发生在按下帧 |
| `repeats` | 按住 1.2 s 至少 4 次、至多 8 次，0.5 s 后计数仍在变化，且第二次激活落在按下后 250 ms（±50 ms 采样步长） |
| `release` | 松开后计数冻结 |
| `leaving` | 按住时把指针移出按钮，计数冻结 |
| `500/100` | 官网示例节奏下 1.2 s 至少 6 次、至多 20 次 |
| `pressed fill` | 按下时填充与静止至少差 3 个色阶 |
| `disabled` | 勾选禁用后按住不计数 |
| `keyboard` | 按住 Space 的计数严格大于按下前的值（实测 1 → 4） |

浅色三轮、深色一轮全部通过；250／250 节奏下按住的采样序列是 `(0.05, 1) … (0.31, 2) … (0.79, 4) … (1.21, 5)`，第二次激活出现在按下后约 0.31 s（250 ms 延迟 + 注入与采样开销），500／100 节奏下 1.2 s 内 8 次。定向破坏五条，探针都按预期报错：

| 破坏 | 探针消息 |
| --- | --- |
| 删掉 `on_press_down` 里的 `start()` | `holding the button 80 ms reported 0 presses, not 1` |
| 删掉 `on_press_up` 里的 `stop()` | `the count kept moving after the release: 4 then 8` |
| `REPEAT_INTERVAL_MS` 改 1000 | `holding 1.2 s reported 1 presses, fewer than 4` |
| 删掉键盘的 `key_start()` | `holding Space reported 1 presses, the same 1 as before it` |
| 只起 `Interval`、跳过一次 `Delay` 节拍 | `the second press arrived at 0.59 s, not one 250 ms delay after the press` |

探针用消息注入代替真实指点设备，触控与"移出后移回"没有覆盖。环境与结果见 [Windows 验证记录](../validation-windows.md)。

## 相关

- [Button](button.md)：外观、状态矩阵、边框与禁用样式。
- [WinUI 样式规范](../winui-style-guide.md)：按钮族的尺寸与内边距来源。
