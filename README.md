# Fluent on Native Shell

**English** | [简体中文](README.zh-CN.md)

**Fluent NSH** is a Rust native desktop component library inspired by Microsoft Fluent 2 / WinUI 3, built on the published Native Shell (`nsh-*` `0.9.0`) crates.

- **Design baseline**: Colors, typography, spacing, motion, and control defaults follow WinUI templates. See the [WinUI style guide](docs/winui-style-guide.md) and the [Fluent token snapshot](design/fluent-tokens.json).
- **Platforms & current status**:
  - **Windows**: Verified on a native desktop for interaction, UI Automation accessibility, and pixel probes. Window content defaults to Segoe UI (WinUI's `XamlAutoFontFamily`).
  - **macOS**: Cross-checked on Apple Silicon with ongoing native desktop verification and visual refinement. Defaults to the system UI font.
  - Any element can override its font family via `font_family`. For the previous GPUI implementation and baselines, see the [migration archive](docs/migration-from-gpui.md).

## Workspace Layout

| Crate / Path | Description |
| --- | --- |
| [`fluent-nsh`](Cargo.toml) | Core library exporting theming, windowing, navigation, icons, and Fluent controls |
| [`fluent-nsh-gallery`](gallery/Cargo.toml) | Full desktop Gallery app exercising public APIs (navigation, settings, icon browser, interactive demos) |
| [`fluent-nsh-showcase`](showcase/Cargo.toml) | Standalone single-control specimens (no sidebar or chrome) for case-by-case WinUI comparison |

## Quick Start

The pinned Rust toolchain (`1.98.0`, MSRV `1.97`) is configured in [`rust-toolchain.toml`](rust-toolchain.toml). Run from the repository root on Windows or macOS:

### Run the Gallery

```sh
cargo run -p fluent-nsh-gallery --locked
```

The Gallery includes a custom title bar, responsive three-mode sidebar navigation (`>= 1008 DIP` docked, `641–1007 DIP` compact icon rail, `< 641 DIP` hidden overlay), `Ctrl+K` search, session state persistence, the Fluent System Icons browser, and **Settings** for theme and backdrop switching:

- **App theme**: Live Light / Dark switching (follows system colors and disables the selector when a Windows contrast theme is active).
- **Window backdrop**: Mica (default), Mica Alt, Desktop Acrylic, and Solid on Windows 11 22H2+; System material (default) and Solid on macOS, falling back to Solid when Reduce Transparency is enabled.

On Windows, you can also launch the minimal standalone demo (Dialog, TextInput, Carousel):

```powershell
cargo run -p fluent-nsh-gallery --bin fluent-nsh --locked
```

### Run Standalone Control Specimens (Showcase)

```sh
cargo run -p fluent-nsh-showcase --bin button --locked
cargo run -p fluent-nsh-showcase --bin auto_suggest_box --locked
cargo run -p fluent-nsh-showcase --bin slider --locked
```

All specimens accept theme-pinning flags for visual review and screenshots:

- `--light` / `--dark`
- `--high-contrast-preview`
- `--reduced-motion`

See the component table below for all available `--bin` targets.

## Controls & Public APIs

### Input & Selection Controls

| Control | Primary APIs | Spec | Showcase `--bin` |
| --- | --- | --- | --- |
| Button | `fluent_button`, `fluent_icon_button`, `fluent_button_with` | [button.md](docs/controls/button.md) | `button` |
| DropDownButton | `fluent_drop_down_button`, `fluent_drop_down_icon_button` | [drop-down-button.md](docs/controls/drop-down-button.md) | `drop_down_button` |
| HyperlinkButton | `fluent_hyperlink`, `fluent_hyperlink_with` | [hyperlink-button.md](docs/controls/hyperlink-button.md) | `hyperlink_button` |
| RepeatButton | `fluent_repeat_button` | [repeat-button.md](docs/controls/repeat-button.md) | `repeat_button` |
| ToggleButton | `fluent_toggle_button`, `fluent_toggle_icon_button`, `fluent_toggle_button_with` | [toggle-button.md](docs/controls/toggle-button.md) | `toggle_button` |
| SplitButton | `fluent_split_button` | [split-button.md](docs/controls/split-button.md) | `split_button` |
| ToggleSplitButton | `fluent_toggle_split_button` | [split-button.md](docs/controls/split-button.md) | `toggle_split_button` |
| CheckBox | `fluent_checkbox` | [checkbox.md](docs/controls/checkbox.md) | `checkbox` |
| RadioButton | `fluent_radio`, `fluent_radio_buttons`, `fluent_radio_buttons_row` | [radio-button.md](docs/controls/radio-button.md) | `radio_button` |
| ToggleSwitch | `fluent_toggle_switch`, `fluent_toggle_switch_with_content` | [toggle-switch.md](docs/controls/toggle-switch.md) | `toggle_switch` |
| Slider | `fluent_slider` | [slider.md](docs/controls/slider.md) | `slider` |
| ComboBox | `fluent_combo_box` | [combo-box.md](docs/controls/combo-box.md) | `combo_box` |
| AutoSuggestBox | `fluent_auto_suggest_box` | [auto-suggest-box.md](docs/controls/auto-suggest-box.md) | `auto_suggest_box` |

For DropDownButton, SplitButton and ToggleSplitButton, `on_open_change` is a request. After the callback, `Some(open)` leaves the decision to the caller; `None` applies the request locally. See [menu state](docs/controls/drop-down-button.md#菜单开合).

### Navigation, Containers & Forms

- **NavigationView** ([`src/navigation_view.rs`](src/navigation_view.rs)): Nested destination groups, responsive three-mode pane layout, search, back history, native accessibility, and `navigation_view_with_content_background` with `Palette::content_layer()` to reveal the window backdrop; floating panes use in-app Acrylic with solid accessibility fallbacks.
- **Dialog** ([`src/dialog.rs`](src/dialog.rs)): Native NSH modal container with 250 ms scale/fade motion, reduced motion and keyboard focus cycling. Each opening focuses the Default cancel button; the primary action uses Accent. After unmount, `on_focus_return` reports a focus attempt, not success. Observe `trigger.on_focus_in` for actual keyboard focus.
- **TextInput** ([`src/text_input.rs`](src/text_input.rs)): Native single-line editor with controlled value, UTF-16 selection, submission, readonly/disabled states, and password masking (`F2` toggles masking while focused).
- **Carousel** ([`src/carousel.rs`](src/carousel.rs)): Side previews, arrow-key wrapping, direction reversal and reduced motion. Two or more slides show Default buttons and a counter. The UIA group names the current slide without exposing duplicate previews.
- **Form & Single-Select Combobox** ([`src/form.rs`](src/form.rs), [`src/combobox.rs`](src/combobox.rs)): `Field`, `Label`, and `Textarea` validation building blocks, plus a searchable single-select Combobox (arrow keys skip disabled items, Enter commits, Escape dismisses).

### Theme, Windowing & Icons

- **Theme & Windowing** ([`src/theme.rs`](src/theme.rs), [`src/window.rs`](src/window.rs)): `FluentTheme` manages palettes, high contrast, and motion preferences; the window API wraps native app startup, custom title bar layout, and system backdrops.
- **Fluent System Icons** ([`src/icons.rs`](src/icons.rs)): Bundles 3,004 icon names and 20,957 SVG variants from Microsoft's MIT-licensed snapshot [`a3de6324`](https://github.com/microsoft/fluentui-system-icons/tree/a3de63245b4fa49c30e20d9838593a105affe774), looked up by exact name, size, style (Regular, Filled, Light, Color), and direction without implicit fallbacks. Regenerate or verify assets with [the icon generator](scripts/generate_icons.py) and the [pinned source archive](https://codeload.github.com/microsoft/fluentui-system-icons/tar.gz/a3de63245b4fa49c30e20d9838593a105affe774) (`python scripts/generate_icons.py <archive.tar.gz> --check`).

## Verification

See [engineering rules](docs/code-standards.md) and the [subsystem map](docs/subsystems/README.md) for contributor guidelines and the full verification matrix.

### Workspace Checks

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo doc --workspace --no-deps --locked
cargo build --workspace --bins --locked
cargo deny --locked check
```

### Windows Automation Probes & Manual Checks

The Python probes under [`scripts/windows/`](scripts/windows) require an interactive Windows desktop, Pillow, and Windows PowerShell (UI Automation). Each probe launches the target binary, asserts UIA trees and pixel expectations, and saves screenshots:

```powershell
# Gallery, controls, form, and navigation probes
python scripts/windows/smoke_windows.py
python scripts/windows/smoke_windows.py --mode reduced-motion --out target/windows-smoke-reduced-motion
python scripts/windows/smoke_windows.py --mode high-contrast --out target/windows-smoke-high-contrast
python scripts/windows/smoke_button_windows.py
python scripts/windows/smoke_controls_windows.py
python scripts/windows/smoke_unified_windows.py
python scripts/windows/smoke_form_windows.py
python scripts/windows/smoke_navigation_windows.py

# Specimen probes (see scripts/windows/ for the full list)
python scripts/windows/smoke_button_specimen.py
python scripts/windows/smoke_auto_suggest_box_specimen.py
python scripts/windows/smoke_slider_specimen.py
```

- Accessibility modes default to launch-flag previews without modifying Windows settings. Pass `--system-settings` when verifying against live Windows Contrast Themes or Animation Effects settings.
- See the [Windows verification record](docs/validation-windows.md) for recorded evidence, Narrator checks, and Chinese IME verification notes.

## Documentation

- [WinUI Style Guide](docs/winui-style-guide.md)
- [Engineering Rules & Component Inventory](docs/code-standards.md)
- [Subsystem Map](docs/subsystems/README.md)
- [Windows Verification Record](docs/validation-windows.md)
- [GPUI Migration Archive](docs/migration-from-gpui.md)

## License

Licensed under [Apache-2.0](Cargo.toml). Bundled Fluent System Icons assets are subject to their included [MIT license](assets/fluent-icons.LICENSE).
