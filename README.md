# Fluent on Native Shell

**English** | [简体中文](README.zh-CN.md)

Fluent NSH is a Rust native component library inspired by Microsoft Fluent 2. The separate [Gallery application](gallery/Cargo.toml) exercises the library’s public APIs in a desktop window. The project uses the published Native Shell (NSH) 0.9.0 crates. The Gallery has Windows and macOS launchers. Windows has been verified on a native desktop. The Apple Silicon target has been cross-checked, and macOS desktop behavior still needs verification.

The [WinUI style guide](docs/winui-style-guide.md) documents the design reference for color, typography, spacing, and control defaults. Window content draws in Segoe UI on Windows, the family WinUI resolves `XamlAutoFontFamily` to; macOS and Linux keep the system UI font, and `font_family` on any element overrides either. The [migration archive](docs/migration-from-gpui.md) retains the previous implementation, component specifications, and visual baselines.

## Run the Gallery

Run from the repository root on Windows or macOS. Rustup selects the pinned toolchain.

```sh
cargo run -p fluent-nsh-gallery --locked
```

The [Gallery](gallery/src/component_gallery.rs) includes Button, Checkbox, RadioButton, ToggleSwitch, TextInput, Dialog, and Carousel samples. RadioButton follows WinUI Gallery with an initially unselected Options group and two colour groups that drive one swatch. The ToggleSwitch page follows WinUI Gallery: a bare switch with a disable option, and a "Toggle work" switch whose Working/Do work content drives a spinning indicator. **Feedback form** demonstrates Field, Label, Textarea, validation, and a searchable single-select Combobox. **Icons** shows the bundled Fluent System Icons by name, size, and style. On Windows, run `cargo run -p fluent-nsh-gallery --bin fluent-nsh --locked` to open the standalone Dialog, TextInput, and Carousel sample.

At a client width of 1008 DIP or more, the 320 DIP sidebar docks and can collapse to a 48 DIP icon rail. From 641 DIP to just under 1008 DIP, the rail is the default and the full sidebar opens over the page. Below 641 DIP, the toggle opens the overlay from a fully hidden sidebar. Expand **Controls → Basic input** to open **Button**, which shows the WinUI Gallery examples: a text button with a disable option, a graphic button, the built-in styles, and long text that wraps, each with a Rust usage example that can be copied while **Source code** is expanded. Press Ctrl+K to focus search and Enter to open the first result. **Settings** opens from the bottom of the sidebar. The Gallery remembers navigation and sample values during the session.

**App theme** switches between Light and Dark. **Window backdrop** offers Mica, Mica Alt, Desktop Acrylic and Solid on Windows 11 22H2 or later. Earlier Windows versions and high-contrast mode use a solid surface. On macOS the choices are System material and Solid, with a solid fallback while Reduce Transparency is enabled. The content area shows that material through WinUI's `LayerFillColorDefault` layer (50 % white in Light, 30 % `#3A3A3A` in Dark), under an 8 DIP top-left corner and a 1 DIP `CardStrokeColorDefault` edge; high-contrast mode fills it solid and drops the edge. Settings apply to the current session.

## Run the showcase

The [showcase](showcase/Cargo.toml) renders one component on its own — no sidebar, no page header, no sample chrome — so a component can be compared with its WinUI page case by case. It starts with Button, following WinUI Gallery's `ButtonPage.xaml`: a text button with its disable switch, a 50 DIP graphic button, WinUI's three built-in styles (Default, Accent and Subtle), and the two wrapping layouts. The AutoSuggestBox specimen follows that page's two cases: a basic cat-breed suggestion box with its chosen-value line, and a search box with a query icon that shows the selected control's icon, title, and description.

The [Slider specimen](showcase/src/bin/slider.rs) follows the four WinUI Gallery Slider examples: simple, range and steps with four live numeric options, outside ticks with a snap-mode selector, and vertical. Slider is not wired into the project Gallery.

```sh
cargo run -p fluent-nsh-showcase --bin button --locked
cargo run -p fluent-nsh-showcase --bin slider --locked
```

`--light`, `--dark`, `--high-contrast-preview` and `--reduced-motion` pin the theme for a review or a screenshot. `scripts/windows/smoke_button_specimen.py` drives the window through every case and saves the light, dark and high-contrast renders.

## Public APIs

[NavigationView](src/navigation_view.rs) accepts groups of nested destinations, icons, and an application-controlled selection. It supplies responsive pane layout, branch expansion, an optional search field and back button, and native navigation semantics. Use `navigation_view_with_content_background` with `Palette::content_layer()` to let the window backdrop show through. In docked and compact rail layouts, the content fill starts at the inner edge of the rounded border. High contrast uses an opaque fill and a transparent border. The floating pane uses an in-app Acrylic treatment with blurred page content, a theme tint, fine grain, and a soft shadow. High contrast and system transparency preferences use solid pane fills. [The Gallery adapter](gallery/src/gallery_navigation.rs) supplies routes, page content, history, and focus after a route change.

[FluentTheme](src/theme.rs) binds the app’s color scheme and provides accessible colors. [The window API](src/window.rs) launches the native backend, creates themed windows, and supplies caption layout and system backdrop controls. The [Gallery settings page](gallery/src/gallery_settings.rs) uses these public APIs for theme and material selection.

[Controls](src/controls.rs) provides the Fluent button, checkbox, radio group, switch and toggle switch. `fluent_button` accepts constant or reactive text (32 DIP minimum height and WinUI's 11/5/11/6 padding). Use `fluent_icon_button` for a named icon-only action or `fluent_button_with` for custom content. All three share the appearance, state styling, and native activation. Details are in the [Button reference](docs/controls/button.md). `fluent_drop_down_button` and `fluent_drop_down_icon_button` add WinUI's drop-down menu button on top of that shell, with the flyout anchored 4 DIP below by default, row styling taken from `MenuFlyout`, in-app acrylic with a solid accessibility fallback, a 250 ms clipped slide-in and an 83 ms fade-out (instant with reduced motion) — see the [DropDownButton reference](docs/controls/drop-down-button.md). `fluent_hyperlink` and `fluent_hyperlink_with` render WinUI's hyperlink button: a 32 DIP box, the accent text colour with its hover and pressed steps, background-only animation, and a single destination with no hover bubble. Enter and Space activate on release, and high-contrast mode uses the system foreground colors over a transparent background — see the [HyperlinkButton reference](docs/controls/hyperlink-button.md). `fluent_repeat_button` keeps firing while the button is held: once on the press frame, then again after `Delay` (250 ms by default) and every `Interval` (250 ms by default), stopping on release, pointer exit, or disable. Space and Return repeat the same way and stop on focus loss. Assistive activation fires once — see the [RepeatButton reference](docs/controls/repeat-button.md). `fluent_radio` returns a controlled `RadioOption` with WinUI's 20 DIP ring and 12 DIP dot, animated on hover and press. `fluent_radio_buttons` and `fluent_radio_buttons_row` arrange options in a single column or row, with one Tab stop per group and arrow navigation that skips disabled items without wrapping. The selected value stays with the caller, and arrow keys roam and select within a group — see the [RadioButton reference](docs/controls/radio-button.md).

`fluent_split_button` shares the anchored menu: its primary half runs a callback, and the chevron opens the menu. It has one Tab stop; Enter and Space activate on release, and F4 or Alt+Down opens the menu. Windows UI Automation can invoke the primary action or expand and collapse the menu separately. `fluent_toggle_split_button` adds a caller-owned checked state: the primary half proposes the opposite value, reports its click, and the control switches to the accent button look. See the [SplitButton reference](docs/controls/split-button.md).

`fluent_toggle_switch` renders WinUI's ToggleSwitch: a 40×20 DIP track, a 12 DIP dot that grows to 14 on hover and a 17×14 capsule anchored 3 DIP from the track edge while pressed, a 154 DIP minimum width, an optional header above the track, and On/Off content that swaps instantly. Hold and drag the knob left or right; releasing at or beyond the midpoint toward the other end toggles the switch, while a shorter drag returns the knob to its original side. The checked fill cross-fades in 83 ms while the knob slides in 167 ms — both instant with reduced motion. Use `fluent_toggle_switch_with_content` for custom On/Off text. See the [ToggleSwitch reference](docs/controls/toggle-switch.md).

`fluent_auto_suggest_box` follows WinUI's editable suggestion field with caller-owned text, caller-supplied suggestions, and an optional query button. Up/Down highlight suggestions and skip disabled rows. Clicking a suggestion or confirming it with Enter reports `on_query_submitted` with the chosen value. Enter without a highlight and the query button submit the current text. The list closes when focus moves elsewhere, the control is disabled, the user presses Escape, or the user clicks outside. Items may carry a 20 DIP icon and a secondary line. See the [AutoSuggestBox reference](docs/controls/auto-suggest-box.md).

## Design sources

The [Fluent 2 token snapshot](design/fluent-tokens.json) is a reference for component work. [The snapshot script](scripts/snapshot-tokens.mjs) captures it from the pinned Fluent UI package. The [bundled icon catalog](assets/fluent-icons.tsv) and [license](assets/fluent-icons.LICENSE) come from Microsoft's [pinned Fluent System Icons snapshot](https://github.com/microsoft/fluentui-system-icons/tree/a3de63245b4fa49c30e20d9838593a105affe774). Use [the icon generator](scripts/generate_icons.py) with the [source archive](https://codeload.github.com/microsoft/fluentui-system-icons/tar.gz/a3de63245b4fa49c30e20d9838593a105affe774) to regenerate assets or check them with `--check`.

## Verify

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo doc --workspace --no-deps --locked
cargo build --workspace --bins --locked
cargo deny --locked check
```

The [Windows probes](scripts/windows) need an interactive desktop, Python with Pillow, and Windows PowerShell. For example, after building both binaries, run `python scripts/windows/smoke_navigation_windows.py` to verify routing, settings, and window backdrops. See the [Chinese guide](README.zh-CN.md#验证) for the full probe commands and [Windows verification record](docs/validation-windows.md) for the evidence and remaining gaps. Contributor guidance is in [the engineering rules](docs/code-standards.md).
