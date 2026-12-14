# Minimal desktop style

Open Settings with **⌘,** on macOS or **Ctrl+,** on Linux. In **Layout**,
select **Minimal** under **Chrome style** and click **Save**.
You can switch back to **Flat** at any time. The glossy Bevel style is not
in Settings; it is turned on only by `chrome_style = "bevel"` in
[`config.toml`](../../configuration.md).

## Tab strip and status bar

The new tab button follows the last visible tab, leaving the rest of the
header available for dragging. A build in progress keeps its indicator.
The status bar shows the working directory and grid size at rest.

| Flat · macOS | Minimal · macOS |
| --- | --- |
| ![Flat tab strip and status bar](flat.png) | ![Minimal tabs in Tokyo Night](macos.png) |

| KDE Plasma | GNOME with the command palette open |
| --- | --- |
| ![Light theme with three window buttons](linux.png) | ![Eight commands and their Linux shortcuts](palette.png) |

## Settings

| Appearance | Layout |
| --- | --- |
| ![Previewing the Tokyo Night palette](appearance.png) | ![Choosing Minimal and saving it](settings.png) |

With `chrome_style = "bevel"` written in `config.toml`, the control shows neither
choice selected, and saving other settings keeps Bevel:

![Settings in the Bevel style, with neither Flat nor Minimal selected](bevel-from-config.png)

These previews use Poopterm's terminal parser, grid and UI renderer with a
sample session. The macOS traffic lights are drawn for the preview. Linux
uses the fallback button layouts for KDE and GNOME. Your desktop's button
settings take priority.

To match the dark preview, use these [configuration](../../configuration.md)
values. The style itself leaves your theme, padding and terminal font alone.

```toml
chrome_style = "minimal"
theme = "tokyo-night"
font_size = 15
padding = 18
show_bottom_bar = true
```

To regenerate these images from the repository root, run

```sh
POOPTERM_MOCKUP_DIR=docs/screenshots/minimal cargo test --bin poopterm -- --ignored desktop_preview
```
