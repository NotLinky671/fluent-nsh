# Border

[Learn](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.border) · [Gallery XAML](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/Border/BorderPage.xaml) · [Gallery code-behind](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/Border/BorderPage.xaml.cs) · [Border.cpp](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/core/core/elements/Border.cpp) · [BrushTransition](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/dxaml/lib/BrushTransition_Partial.cpp) · [WUCBrushManager](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/components/brushes/WUCBrushManager.cpp)

`fluent_border` 是 WinUI `Border` 的容器实现：在唯一一个子元素周围绘制背景、描边、圆角和内边距，自身没有模板、视觉状态或独立的 UI Automation 节点。`Background`、`BackgroundSizing`、`BorderBrush`、`BorderThickness`、`CornerRadius`、`Padding` 与可选的 `BackgroundTransition` 均为响应式参数。只有 `Background` 在设置过渡时做线性 RGB 颜色插值，其余几何与描边即时更新。

源码在 [`src/controls/border.rs`](../../src/controls/border.rs)，独立样张在 [`showcase/src/bin/border.rs`](../../showcase/src/bin/border.rs)，Windows 原生探针在 [`scripts/windows/smoke_border.py`](../../scripts/windows/smoke_border.py)，动效分析反例在 [`scripts/windows/test_smoke_border.py`](../../scripts/windows/test_smoke_border.py)。实测记录见 [Windows 验证记录](../validation-windows.md)。

## 入口与参数

### `fluent_border`

```rust
fluent_border(
    settings: BorderSettings,
    child: impl IntoElement,
) -> impl Element + Styled
```

### `fluent_border_empty`

```rust
fluent_border_empty(
    settings: BorderSettings,
) -> impl Element + Styled
```

两者共用同一外壳；`fluent_border_empty` 不挂载子元素，此时布局尺寸等于描边加内边距，与 WinUI `Border::MeasureOverride` 一致。子元素按 WinUI 的默认布局占满扣除描边和内边距后的内容区，可通过子元素自身尺寸限制或对齐方式改变。

### `BorderSettings`

| 字段 | 类型 / 默认值 | 对应 WinUI 属性与说明 |
| --- | --- | --- |
| `background` | `Prop<AdaptiveColor>`，`AdaptiveColor::TRANSPARENT` | `Background`。同时透明于浅色与深色的值视为 `null` 笔刷；只在一个外观透明的值仍是真实笔刷。 |
| `background_sizing` | `Prop<BackgroundSizing>`，`InnerBorderEdge` | `BackgroundSizing`。背景止于描边内沿，或铺到描边外沿。 |
| `border_brush` | `Prop<AdaptiveColor>`，`AdaptiveColor::TRANSPARENT` | `BorderBrush`。描边环颜色；为透明时描边仍占用布局空间。 |
| `border_thickness` | `Prop<Edges<f32>>`，四边 `0` | `BorderThickness`，DIP，顺序 `[top, right, bottom, left]`。 |
| `corner_radius` | `Prop<Corners<f32>>`，四角 `0` | `CornerRadius`，DIP，顺序 `[top_left, top_right, bottom_right, bottom_left]`。 |
| `padding` | `Prop<Edges<f32>>`，四边 `0` | `Padding`，DIP，描边与子元素之间。 |
| `background_transition` | `Prop<Option<BrushTransition>>`，`None` | `BackgroundTransition`。默认 `None`，背景颜色变化即时生效。 |

链式构造器：`.background(...)`、`.background_sizing(...)`、`.border_brush(...)`、`.border_thickness(...)`、`.border_thickness_all(...)`、`.corner_radius(...)`、`.corner_radius_all(...)`、`.padding(...)`、`.padding_all(...)`、`.background_transition(...)`。`*_all` 接受 `impl Into<Prop<f32>>`；非等边与分角参数使用 `Edges::from([top, right, bottom, left])` / `Corners::from([top_left, top_right, bottom_right, bottom_left])`。

描边、圆角与内边距中的负数、零、`NaN` 和无穷值按 `0` 处理。所有 `Prop` 可绑定信号或 `computed`，修改后随下一帧布局/绘制生效。

### `BackgroundSizing`

| 变体 | 默认 | 含义 |
| --- | --- | --- |
| `InnerBorderEdge` | 是 | 背景层从内容盒（描边内沿）开始，四角半径减去相邻描边的较大者，最小为 `0`。 |
| `OuterBorderEdge` | 否 | 背景层向四边外扩一个布局吸附后的描边宽度，铺到外沿，四角使用原始圆角。 |

### `BrushTransition`

```rust
pub const BRUSH_TRANSITION_DEFAULT_MS: f32 = 150.0;

pub struct BrushTransition {
    pub duration: Prop<f32>,
}
```

`BrushTransition::new()`（或 `Default`）的 `duration` 为 150 ms，对应 WinUI `0:0:0.150`；`.duration(...)` 可传常量或响应式值。时长按 Windows Composition 的 1 ms 至 24 天范围夹取：`<= 0` 变为 1 ms，`NaN` 按即时切换处理，正无穷夹到 24 天。减少动效或 `None` 过渡时背景即时切换。`BackgroundTransition` 只影响 `background` 的颜色变化，不影响 `border_brush`、`border_thickness`、`corner_radius`、`padding`、`background_sizing` 或子元素。

## 布局与几何

- 根元素是一个相对定位的网格，原生描边环、四角圆角和内边距由根元素承载；背景是位于根元素 padding box 中的绝对定位层，禁止指针事件并从无障碍树隐藏。根元素不设置 `overflow_hidden`，因此**不裁剪子元素的圆角**，与 WinUI `Border` 一致。
- 子元素在扣除描边与内边距后的矩形内布局；`BorderThickness` 即使使用透明描边仍占用空间；空边框的测量尺寸为四边描边加内边距。
- 背景层与原生描边环共用 NSH 的器件像素吸附宽度 `((width * ratio + 1e-3).floor().max(1.0)) / ratio`，使背景边缘和圆角与描边对齐。150% DPI 下 5 DIP 描边实测为 7 像素（约 4.7 DIP）；这是 NSH 布局像素取整的结果，探针按 ±1.5 DIP 容差核对。
- `InnerBorderEdge` 的内角半径按 NSH 内角规则由相邻吸附描边宽度的较大者扣减，保持 `>= 0`；`OuterBorderEdge` 的外扩量使用同一吸附宽度。探针在 150% DPI 下用 50% 透明蓝色描边验证：`InnerBorderEdge` 的 8 DIP 描边带叠在页面上，`OuterBorderEdge` 叠在背景上，两者 RGB 相差明显。
- 背景层的圆角在 `InnerBorderEdge` 下可能因描边大于圆角而被夹为直角；`OuterBorderEdge` 使用调用方给出的圆角。圆角是四个独立半径，支持不对称四边和四角（探针用 `[4,12,8,20]` 描边与 `[6,10,14,18]` 内边距核对）。

## 样式与语义

`Border` 是装饰性容器，没有默认模板、视觉状态、焦点或自己的 UIA peer；背景层是装饰层，不进入 Tab 顺序也不重复暴露。子元素按自身语义出现在 UIA 树中（样张文本 `Text inside a border` 作为启用的 `Text` 节点出现），命中测试由 NSH 的矩形边界处理。`BorderSettings::default()` 与 WinUI 一致：无背景、无描边、零描边宽、零圆角、零内边距、`InnerBorderEdge`、无过渡。

## 动效

WinUI `Border` 没有默认模板或 Storyboard；只有显式设置 `BackgroundTransition` 后，`Background` 的新实色 `SolidColorBrush` 才按 `BrushTransition.Duration` 做线性 RGB 插值。`BorderBrush`、几何、内边距、圆角、`BackgroundSizing` 和子元素都不参与过渡。WinUI 只在笔刷实例替换且新旧颜色不同且新笔刷为实色时启动动画；目标为 `null` 时立即清除；旧值为 `null` 时新颜色从透明淡入；动画未完成时再次替换，从当前在屏颜色重新开始完整时长；系统关闭动画（或减少动效）时直接落到终态。

| 触发 / 起态 → 终态 | 层与属性、起止值、轴心或裁剪 | 延迟、时长、曲线 / 关键帧 | 中断策略、减少动效终态 | 上游依据、实现差异、观测量 |
| --- | --- | --- | --- | --- |
| 背景颜色 A → 背景颜色 B（均非全透明，`Some(BrushTransition)`） | 仅背景层颜色，线性 RGB；描边、圆角、子元素不变 | 默认 150 ms，可设；线性（无延迟）；NSH 颜色过渡只声明 `COLORS`，不声明 `SHAPE` 或位移 | 中途再次改变时从当前在屏颜色开始并重置完整时长；减少动效、`None`、`NaN` 即时 | `Border.cpp` 与 `WUCBrushManager::SetUpBrushTransitionIfAllowed`。实测浅色 150 ms 默认红→蓝拟合 162.6 ms、7 个变化帧、RGB 线残差 ≤3.2、R²=0.9985；深色 158.6 ms（≤6.6，0.9912）；高对比度预览 152.9 ms（≤4.5，0.9959）。反向蓝→红浅/深/高对比度分别 149.7 / 145.9 / 166.9 ms。 |
| 自定义 600 ms 红 → 蓝 | 同上 | 600 ms 线性 | 同上 | 实测浅色拟合 604.7 ms、25 个变化帧、最大时间线残差 15.0 ms、R²=0.9992；深色 600.8 ms（24.9 ms，0.9978）；高对比度 605.8 ms（7.8 ms，0.9996）。`require_linear` 检查 R²≥0.985。 |
| 进行中的红 → 蓝在约 61 ms 时改为绿 | 背景层从当前在屏的蓝方向颜色继续到绿，不回跳到红 | 重新开始完整 150 ms 线性；“从当前颜色起算”的拟合起点取第二次点击前最后一帧蓝线颜色 | 第二次点击在捕获到首个蓝线中间帧后发出；最终绿；减少动效即时 | 实测浅色第二次点击在 t=61.2 ms，重启起点 (140,59,95)，拟合 150.2 ms、R²=0.9849、RGB 残差 ≤9.5；深色起点 (139,59,95) 拟合 137.4 ms；高对比度起点 (172,44,76) 拟合 167.9 ms。 |
| 背景颜色 → 全透明（WinUI `null` 目标，或减少动效/无过渡） | 背景层立即移除，露出页面；无中间混合帧 | 0 ms，瞬切 | 不播放淡出；探针检查所有帧只出现旧色或页面画布色 | 实测浅色点击后 t=13.5 ms 仍为蓝、t=39.1 ms 即为画布色并在后续保持；深色 t=13.6 ms 蓝、t=39.9 ms 画布色；无中间帧。 |
| 全透明（旧 `null`）→ 非透明颜色 | 背景层从透明（露出页面）到新颜色 | 默认 150 ms 线性 RGB | 已完成帧不得回退；减少动效即时 | 浅色拟合 164.0 ms（7 个变化帧，最大线残差 18.9 ms，R²=0.9656）；深色 152.7 ms（0.9930）；高对比度 150.5 ms（0.9968）。占页面画布到目标色的 RGB 线。 |
| 背景颜色变化但 `BackgroundTransition = None` | 背景层直接换色 | 0 ms | 无中间帧 | 实测浅色禁用过渡后红蓝切换：t=13.3 ms 仍为蓝、t=39.0 ms 即红并保持。 |
| 减少动效（任意背景变化） | 背景层直接换色/清除 | 0 ms | 主题 `reduced_motion()` 使实际时长取 0；控件状态不依赖动画完成 | 浅色红→蓝：t=13.5 ms 红、t=39.4 ms 蓝；深色 10.9→36.9 ms；高对比度 10.2→29.4 ms；无中间色。清除同样直接到画布色。 |
| `BorderBrush` / `BorderThickness` / `CornerRadius` / `Padding` / `BackgroundSizing` / 子元素变化 | 描边环或几何属性 | 0 ms（即时） | 无过渡；与背景过渡并行时只有背景颜色插值 | 单测检查根元素 `transition == None`、背景层只含 `COLORS` 且不含 `SHAPE`。样张探针通过滑块与单选组切换这些属性时直接观测到新描边带宽/填充色。 |

### 实现要点与容差

- 背景层使用 `.transition_colors().duration(...).ease_linear()`；时长闭包读取目标背景、`background_transition` 与 `theme.reduced_motion()`。目标为全透明（两个外观的 alpha 均 `<= 0`）或过渡缺失时返回 0 ms，强制 NSH 立即应用目标；正时长夹取到 `[1 ms, 24 天]`。
- 由于过渡只声明颜色属性，改变背景尺寸/位置/圆角或描边宽度时几何立即重排，不会插值尺寸；全部几何属性仍与描边宽度共用吸附和圆角计算。
- 探针在独立窗口中使用 `PrintWindow` 逐帧采样中心像素（不使用真实鼠标、不激活窗口；按钮和滑块用 `PostMessageW` 点击），以点击前单调时间为起点。拟合时长容差为 `max(45 ms, 预期值 × 12%)`；150 ms 默认/反向路径允许最大时间线残差 28 ms，600 ms 路径允许 34 ms；RGB 线残差默认 ≤8，握手重启路径放宽到 ≤30 以容纳第二次点击的处理延迟。采样约 20–25 ms/帧，受捕获/合成帧率和 150% DPI 取整影响，因此不声称测得的拟合值精确等于 150 ms。
- 动作分析反例测试覆盖错误方向、缺少中间帧、错误时长、缓动曲线、非单调进度、偏离 RGB 线、错误终态，以及握手时跳回红色能被投影识别，见 [`scripts/windows/test_smoke_border.py`](../../scripts/windows/test_smoke_border.py)。

## 已知限制与偏差

- **笔刷模型**：NSH 用 `AdaptiveColor` 表示每个外观的纯色，没有 WinUI `Brush` 的对象身份、渐变、图片或独立 `SolidColorBrush`。因此只要 `background` 值改变（且过渡启用、目标非全透明）就会启动过渡；WinUI 修改同一 `SolidColorBrush` 实例的 `Color` 不会触发 `BrushTransition`。本库没有对应的“同一实例”区分。
- **`null` 的表示**：两个外观都全透明（`adaptive.a <= 0`）视为 `null`；只在一个外观全透明、另一个不透明的值仍是真实颜色并参与过渡。目标 `null` 立即清除；旧 `null` 到颜色淡入，与上游一致。若需要显式的“有 alpha 的透明色”，为浅/深外观分别提供所需 alpha。
- **插值空间与 alpha**：Windows Composition 按 RGB 线性插值；NSH 的颜色过渡在预乘 RGBA 上插值。对不透明色之间的过渡，实测颜色落在 sRGB 起始—目标直线上；全透明到不透明的淡入也落在页面画布到目标色的直线上。半透明目标色与半透明起始色的精确 alpha 曲线未逐帧核对，不能据此声明与 Composition 的中间 alpha 完全一致。
- **内角半径**：`InnerBorderEdge` 的内角半径采用 NSH 的内角规则（减去相邻描边的较大者）；与 WinUI Composition 在描边/圆角非等宽时的细节未做逐像素对照，探针只验证了非等宽描边/内边距的总占用与 50% 透明描边带的合成差异。
- **布局取整**：描边宽度在布局阶段由 NSH 吸附到器件像素（向下取整、至少 1 像素）；例如 150% DPI 下 5 DIP 渲染为 7 像素（约 4.7 DIP）。这与 WinUI 的布局取整公式不完全相同，且未在同一 DPI 的 WinUI 窗口中逐像素比较。
- **命中区域**：WinUI `Border` 的圆角参与命中测试；本库根元素在 NSH 中按矩形边界命中。背景层自身禁止指针事件，子元素按自身命中区域工作；圆角控件若需要严格圆角命中，需由调用方裁剪或判定。该差异未被自动化探针覆盖。
- **不裁剪子元素**：WinUI `Border` 不裁剪子元素到圆角；本库同样不裁剪，因此大圆角下子元素会超出背景圆角（样张 `no-clip` 用例的紫色子元素四角均为紫色），需要裁剪时应使用外层裁剪容器。
- **未实现的属性与组合**：不提供 `ChildTransitions`（如 `EntranceThemeTransition`）及任意 `TransitionCollection`；没有模板、视觉状态、焦点、自身 UIA 角色；不支持多个子元素（WinUI `Border.Child` 也是单个子元素，空边框用 `fluent_border_empty`）。样式/主题通过 `AdaptiveColor` 由 NSH 解析，不自动读取 Windows 系统高对比度强调色，除非调用方传入主题令牌。
- **平台验证**：只在 Windows 11 x64 26300、150% DPI、NSH 0.11.1 实测 light、dark、high-contrast-preview 和主题强制减少动效；未验证真实系统高对比度/减少动效开关、RTL 布局、触摸/键盘路径（Border 本身无交互）、屏幕阅读器完整遍历、IME、其他 DPI、macOS 构建或真实窗口，以及逐帧对照真实 WinUI 窗口。

## 样张

```sh
cargo run --locked -p fluent-nsh-showcase --bin border
```

默认只显示 WinUI Gallery `BorderPage.xaml` 的 Border 案例：白色 `#FFFFFF` 背景、金色 `#FFD700` 2 DIP 描边、8/5 DIP 内边距与 18 DIP 黑色文本 `Text inside a border`。下方提供 Gallery 的选项：

- `BorderThickness` 滑块：最小值 0、最大值 10、步长 1、默认值 2，绑定 `border_thickness_all`。
- `Background` 单选组：Green（`#008000`）、Yellow（`#FFFF00`）、Blue（`#0000FF`）、White（`#FFFFFF`），默认 White，绑定背景层。
- `BorderBrush` 单选组：Green（`DarkGreen`，`#006400`）、Yellow（`Gold`，`#FFD700`）、Blue（`DarkBlue`，`#00008B`）、White（`#FFFFFF`），默认 Yellow，绑定描边环（颜色映射取自官方 `BorderPage.xaml.cs`）。

`--geometry` 与 `--motion` 是探针专用隐藏模式：前者用固定高对比色案例展示 `BackgroundSizing`、不裁剪子元素、空边框和四边不等描边/内边距；后者用按钮驱动 360×200 DIP 背景、过渡开关与 150/600 ms 时长，显示变更计数和当前过渡状态，以便 `PrintWindow` 采样动画。没有参数时样张不显示这两个区域。`--gallery` 等同于默认显示 Gallery（保留给既有脚本）。

## 验证

- Rust 无窗口单测（`cargo test --locked -p fluent-nsh --lib controls::border`，8 项通过）：WinUI 默认值、构造器覆盖、非法几何按 0 处理、NSH 描边吸附、内角半径、`BackgroundSizing` 几何、过渡时长夹取与减少动效/全透明处理，以及挂载后的根样式（不裁剪、只有背景层带 300 ms 颜色过渡、线性曲线、只含 `COLORS`）。
- Windows 原生探针（`python scripts/windows/smoke_border.py --exe target/debug/border.exe`，不移动真实鼠标、不激活窗口；`PostMessageW` 点击、UIA 读取、`PrintWindow` 截图）：
  - `gallery`：默认 2 DIP 金边/白底/黑字、UIA 选项范围与默认选中状态；用 posted 点击依次切换 Background 四色和 BorderBrush 四色（含白边叠蓝底）并核对填充/四边描边带；用 posted 点击滑块轨道到 5/10/0 DIP 并核对 UIA 值与四边渲染带宽。
  - `geometry`：Inner/Outer 260×140 DIP 外框、18 DIP 子元素内缩、描边带合成与差异、32 DIP 圆角不裁剪子元素、空边框 20 DIP 内层 + 6 DIP 描边 = 32 DIP、四边不等描边/内边距。
  - `motion`：默认 150 ms 正反向、600 ms 自定义、中途改绿、清除立即生效、透明→颜色淡入、禁用过渡即时切换、重新启用不改色值、读显计数 `Background changes`。
  - 主题矩阵 light / dark / high-contrast-preview 三个用例全部通过；`--reduced-motion` 的 motion 在三个主题下通过（背景变化只出现旧色/新色，无中间帧）。
  - 结果与截图保存在 `target/border-final/`（本地产物，不进入版本控制）；最终二进制 SHA-256 为 `059b5caaa75ff2a39c230ece59b217203c847be25a1e6c087ab15329dd365d18`。探针的动效分析反例测试 `python -m unittest discover -s scripts/windows -p 'test_smoke_border.py'` 9 项通过。
  - 默认无参数样张另经 UIA 核对只包含 Border Gallery 标题、说明、`Text inside a border`、`BorderThickness` 滑块与 Background/BorderBrush 两组选项，不包含 `Border geometry` 或 `Border background transition`；截图在 `target/border-final/default/default.png`。

实际环境、完整命令结果与未验证项见 [Windows 验证记录](../validation-windows.md)。
