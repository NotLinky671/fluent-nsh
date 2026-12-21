# PasswordBox

对应 WinUI 3 的 `PasswordBox`（上游模板快照 `144a053`）：默认遮住密码，聚焦且可揭示时在字段右端提供按住显示按钮，并支持始终隐藏与始终可见。字段复用本库的[共享单行输入外壳](../../src/controls/text_field.rs)，外观和交互按 PasswordBox 模板实现；源码在 [`src/controls/password_box.rs`](../../src/controls/password_box.rs)，独立样张在 [`showcase/src/bin/password_box.rs`](../../showcase/src/bin/password_box.rs)，Windows 原生探针在 [`scripts/windows/smoke_password_box.py`](../../scripts/windows/smoke_password_box.py)。

## 入口与参数

### `fluent_password_box`

```rust
fluent_password_box(
    header: impl Into<Prop<Option<SharedString>>>,
    password: Signal<String>,
    settings: PasswordBoxSettings,
    change: impl Fn(SharedString) + 'static,
) -> View
```

`header` 是字段上方的标题，也作为输入框的无障碍名称；`None` 或空串不画标题，此时名称退回占位符。`placeholder` 与标题都可以随信号在运行时更新；无标题字段的无障碍名称跟随新占位符，不需要重建控件。`password` 是调用方持有的当前值。`change` 在用户编辑后收到下一次文本；调用方在 `change` 回调内同步把它写回 `password`，这次编辑及其揭示资格才会保留。

这是受控输入：一次被接受的编辑先更新本帧的草稿，并在渲染结束后等调用方写回；如果调用方不写回（或只写回一部分），下一帧重新以 `password` 为准。拒绝写回的调用方仍会为每次用户编辑收到 `change`，界面随后恢复旧值。程序化修改 `password` 会立即更新原生编辑器和遮罩状态，不调用 `change`。**写回来源按同步调用区分**：只有 `change` 回调正在同步执行时对 `password` 的写入才被当作这次编辑的受控写回；该窗口关闭后，即使字段仍保持焦点，定时器、其它事件处理器或父状态更新对 `password` 的替换也是外部程序化写入。请勿在 `change` 内延迟到下一任务再写回，否则它会被当作外部替换并撤销揭示资格。`change` 接收 `SharedString`，本实现不把它视为安全擦除或机密容器。

字段横向铺满父容器，最小宽度 64 DIP。需要固定宽度时在外部加定宽视图：

```rust
view().w(px(300.0)).child(fluent_password_box(
    Prop::bind(|| Some(SharedString::from("Password"))),
    password,
    PasswordBoxSettings::new(),
    move |next| password.set(next.to_string()),
))
```

标题可以绑定信号，切换为 `None` 或空串会隐藏标题并改变无障碍名称，不需要重建控件。

### `PasswordBoxSettings`

| 方法 | 类型 | 默认 | WinUI 属性与语义 |
| --- | --- | --- | --- |
| `placeholder` | `impl Into<Prop<SharedString>>` | `""` | `PlaceholderText`。值为空时显示；没有标题时也用作无障碍名称。 |
| `reveal_mode` | `impl Into<Prop<PasswordRevealMode>>` | `Peek` | `PasswordRevealMode`：`Peek` 显示按住揭示按钮，`Hidden` 始终遮蔽且不要按钮，`Visible` 始终以普通文本显示且不要按钮。 |
| `max_length` | `impl Into<Prop<u32>>` | `0` | `MaxLength`。零表示不限制，传入原生编辑器的无限值；正数限制 Unicode 标量值（Rust `char`）数量，NSH 不会在一个用户感知字符簇中间截断。 |
| `disabled` | `impl Into<Prop<bool>>` | `false` | `IsEnabled=false`：不取焦点、不接受编辑，也不显示或响应揭示；值和标题切换为禁用配色。 |

每个 `Prop` 都可以在运行时随信号变化。`PasswordRevealMode` 是 `Clone + Copy + Debug + Default + PartialEq + Eq` 的公开枚举。切换模式、禁用、清空值或失去焦点时，凡不再成立的揭示都会立即撤销；例如按住按钮时值被清空，按钮消失，稍后的松键不会把旧状态带回来。

**揭示资格**按 WinUI 规则独立于值和焦点维护：每次获得焦点时撤销；只有用户在一次空值基础上输入出非空文本，才授予当前焦点会话的揭示资格。重新聚焦一个已有密码（包括程序化写入的密码）、在已有密码后追加或删除字符、直接程序化写入非空值，都不能授予资格；需要清空并重新输入。用户把文本删到空值会立即撤销资格，之后必须再次从空值输入。调用方拒绝输入提案并恢复空值时同样不会留下资格。**已有资格不会延续到外部替换的新密码**：在 `change` 回调窗口之外，只要程序化写入把密码改成不同的非空值，就会立即撤销资格；若正在按住、持久预览或 `Alt+F8` 显示旧值，预览也在同一更新中撤销。即使字段保持焦点、新密码仍非空，眼睛按钮也不会保留或重新出现。`change` 回调内同步写回本次编辑（包括写回归一化形式）仍保留资格；写回空值则撤销。清空后由用户重新输入可再次取得资格。完整判定由纯函数和真实 NSH `Runtime` 单测覆盖，见[本轮复审验证记录](../validation-windows.md#password-box)。

## 外观与布局

| 项 | 值 | 说明 |
| --- | --- | --- |
| 最小宽度 / 默认宽度 | 64 DIP / 填满父容器 | 与共享字段的 `NumberBoxMinWidth` 下限一致。 |
| 字段 | 高 32 DIP、圆角 4 DIP、1 DIP 描边 | 使用共享 `text_field` 外壳、主题配色与 2 DIP 聚焦底边。 |
| 标题 | 14 DIP、行高 20 DIP、下间距 8 DIP | 未禁用用 `ink`，禁用用 `disabled_text`。 |
| 文本 | 14 DIP 常规，左内边距 10 DIP；右内边距 6 DIP，显示揭示列时留 36 DIP | 字段有无投射到布局的揭示列由可用性决定；按钮列 30 DIP。 |
| 揭示命中区 | 30 × 32 DIP，贴字段右侧，不进入 Tab 顺序 | 与输入区并列，不抢走原生编辑器的焦点、插入点或选区。 |
| 揭示底板 | 26 × 24 DIP，左 0、上 4、右 4、下 4，圆角 4 DIP | 按模板 `Margin="0,4,4,4"` 从 30 DIP 列中扣除右、下留白。 |
| 揭示图标 | 12 DIP，`fluent_glyph("eye")`，缺失时用内置 12 px SVG 眼睛 | 常态 `muted`，按住时 `ink_tertiary`；图标和底板不接收指针，也不单独进入无障碍树。 |
| 揭示宽度门槛 | 字段自身宽度严格大于 `5em`；默认 14 DIP 字号即严格大于 70 DIP | 70 DIP 不显示，71 DIP 显示；事件缩放与 DPI 不影响 DIP 判定。 |

字段的文字与占位符处于同一个原生输入节点；遮蔽由 NSH 输入框的受保护呈现状态负责，而不是把密码替换成 `•` 字符串。`Visible` 直接显示原文本；`Peek` 的按下预览则在遮蔽编辑器之上绘制一个只读的明文输入层。样张和探针只记录长度与回调次数，不打印密码。

## 揭示与遮蔽

`Peek` 的揭示按钮只在字段**可用、聚焦、非空、宽度超过门槛且当前拥有揭示资格**时存在；`Hidden` 与 `Visible` 永不创建它。按住指针时，`on_press_down` 清除辅助技术持久揭示并进入按住状态，`on_press_up` 退出，按钮与预览在同一帧更新。指针松开后若字段仍满足条件，按钮回到「显示密码」状态。

`Peek` 只有一个始终受原生密码保护、可聚焦并接收编辑的输入框。遮蔽时直接显示它的圆点；显示原文时，在其上叠加一个只读、不可聚焦、`pointer_events(None)`、对无障碍元素隐藏的原生明文层。预览层绘制在输入文字之上、共享描边之下：它盖住圆点，但不会盖住字段背景、圆角或聚焦底边，所以按住揭示前后输入框外观保持一致。`Hidden` 始终保持遮蔽；`Visible` 直接使用可访问的原生明文输入（这是显式选择显示密码的模式）。`Peek` 的预览层仅在按钮可用且「按住」或「持久揭示」或「Alt+F8 按住」之一成立时挂载；其余情况移除。按钮可用性、资格变化以及松开、失焦、禁用、清空、宽度不足、外部密码替换和模式切换都由单测约束；其中外部替换会同时撤销资格与预览，不会让新密码沿旧的按住状态或持久状态显示。

指针揭示是**按住时有效**：离开按钮但尚未松键时状态仍持续到 `on_press_up`，随后再次遮蔽。`on_press` 只在事件没有指针位置（`clicks == 0`，即 UI Automation `Invoke`）时切换一个**只影响视觉预览的**持久揭示；它不解除主编辑器的密码保护，物理点击的提交不改变结果。持久预览可以再次 `Invoke` 关闭，也会在失焦、禁用、清空、宽度不足、资格撤销、外部密码替换或离开 `Peek` 时撤销。这个持久开关是本库为没有指针按住概念的辅助技术动作提供的约定，不等同于鼠标按住。

Windows 上还支持 WinUI 的 `Alt+F8`：焦点在可揭示的 `Peek` 字段时，NSH 投递快捷键按下事件，控件随即轮询系统物理按键状态，只有 `Alt` 与 `F8` 同时按住才保持预览，每约 16 ms 复查一次。松开任一键、字段失焦或窗口失焦都会结束预览并停止轮询。它走同一个只读明文层，不改变主编辑器的受保护状态；其它平台不实现该 Windows 专属手势。快捷键没有自己的补间，也不改变减少动效下的呈现。

按钮底板只在组悬停或按下时绘制：悬停且没有按住或持久揭示时用 `subtle_fill_hover`，按住或持久揭示时用 `subtle_fill_pressed`，组激活也用 `subtle_fill_pressed`。没有悬停、按下或持久揭示时不画底板。它使用即时状态切换，没有补间；WinUI PasswordBox 模板本身也没有为揭示按钮声明视觉过渡，因此减少动效下没有额外差异。

## 状态矩阵

| 状态 | 文字 | 揭示按钮 | 底色 / 边框 |
| --- | --- | --- | --- |
| 可用、未聚焦、Peek | 无值用 `muted` 占位符；有值遮蔽 | 省略 | 共享字段静止状态。 |
| 可用、聚焦、Peek、有值、>70 DIP 且有揭示资格 | 默认遮蔽；指针按住、持久预览或 `Alt+F8` 时上方显示原文，主编辑器仍受保护 | 显示「Show password」；预览期间「Hide password」 | 共享字段聚焦状态；按钮底板/图标见上。 |
| 可用、聚焦、Peek、空或 ≤70 DIP | 空显示占位符；有值保持遮蔽 | 省略 | 同共享字段。 |
| 可用、聚焦、Peek、>70 DIP 但无资格（种子值、重新聚焦，或外部程序化替换了新密码） | 保持遮蔽；外部替换也会关闭已显示旧值的预览 | 省略；清空并由用户重新输入后恢复 | 同共享字段。 |
| Hidden | 始终遮蔽；空值时占位符 | 始终省略 | 同共享字段。 |
| Visible | 始终显示原文 | 始终省略 | 同共享字段。 |
| 禁用 | `disabled_text`；有值仍遮蔽 | 省略、不能聚焦 | 共享字段禁用状态。 |
| 物理按住后松开 / 失去焦点 | 恢复遮蔽 | 可用时回到「Show password」；失焦后整个按钮省略 | 恢复相应常态。 |
| 辅助技术 `Invoke` | 只切换上方明文预览；主编辑器、UIA 值和剪贴板路径仍受保护 | 可用时名称随之切换 | 悬停时持久预览用 `subtle_fill_pressed`。 |

## 无障碍与输入

- 标题非空时作为输入框的可访问名称；没有标题时退回占位符。标题和占位符都可动态变化，无标题字段在运行中改占位符后无障碍名称同步更新。
- 揭示命中区使用 `Button` 角色，默认名称 `Show password`，按住或持久预览时为 `Hide password`，使用 `on_press_down` / `on_press_up` / `on_press` 响应指针与辅助技术动作，且 `focusable(false)`，不会成为额外 Tab 停点。
- `Peek` 遮蔽期间，唯一进入 UI Automation 的原生输入框始终报告密码受保护状态且不公开值；视觉预览层对无障碍元素隐藏。按住指针、UI Automation `Invoke` 的持久预览或 `Alt+F8` 都不会把明文放进 UIA 名称、值或受保护正文。样张快照只含状态、长度和按钮名称，不记录真实输入。输入提示、焦点、文本选区与插入点由原生单行输入框负责。
- 字段由 `text_field` 共享聚焦环和焦点底边；Enter、方向键、输入法、选择与原生编辑行为沿用该输入框。
- `Disabled` 同时设原生 `focusable(false)` 与 `disabled`；即使通过程序化写入有值，也不显示揭示按钮。

## 安全边界与已知偏差

- **不是机密存储**：`Signal<String>`、草稿与 `change` 提案都是普通 Rust 字符串/共享字符串；不加密、不锁页、不在丢弃时清零，也可能出现在内存转储、应用日志或调用方自己的状态里。需要这些保证的应用必须使用自己的安全内存层，并避免把密码写进日志或调试 UI。`Peek` 的主编辑器在预览期间仍屏蔽 UIA 值与剪贴板 Copy/Cut 路径，但只读明文层仍会以普通文本在屏幕像素上显示；`Visible` 按设计是可访问的原生明文输入。`Hidden` 从未提供明文层。
- 默认值是 `Peek`、空占位符、无长度上限和启用，与 WinUI 一致。最高长度按原生编辑器使用的 NSH 0.9 文本模型计 `char`，不是 UTF-16 单元；该模型的单元测试覆盖代理对、组合重音与 ZWJ 字符簇不被截断。本 PasswordBox 原生探针验证 ASCII 输入到上限后不再增加长度和 `change` 次数，未单独用 UI Automation 复测这些非 ASCII 边界或输入法组字。
- 上游没有针对揭示按钮的视觉过渡；本库只实现模板中的 Button / PointerOver / Pressed 状态。样张在减少动效外观下通过，说明行为不依赖补间，而不是额外添加一套动画。样张的 `Deferred set reactive` 动作把外部替换安排在 5 秒后，供探针先重新聚焦、从空值输入并启动持久预览，再观察定时替换撤销资格和预览；该扩展未在本轮重新执行原生探针，见[验证记录](../validation-windows.md#password-box)。
- 这是字段的公开 API 子集：提供 `Header`、`Password`、`PlaceholderText`、`PasswordRevealMode`、`MaxLength`、`IsEnabled` 及 `change` 提案，没有暴露模板选择器、光标属性、撤销历史或 WinUI 的其它附加事件。修改密码的请求由调用方写回控制；不提供 `PasswordChanging` 取消委托。
- 通过辅助技术 `Invoke` 切换的持久视觉预览是本库明确的辅助功能约定；原生 WinUI 的鼠标 / 触控语义仍是按住显示、松开隐藏。`Alt+F8` 与轮询仅 Windows 实现。触摸、真实系统高对比度（探针用高对比度预览主题）和 macOS 未在本机实测；未验证所有输入法与密码管理器覆盖路径。
- 实现复用 NSH 的原生单行编辑器与本库共享的 `text_field`，不是复制 XAML 模板引擎；几何、颜色令牌与可访问状态按快照和本库主题系统实现，像素验收范围见 [Windows 验证记录](../validation-windows.md#password-box)。
