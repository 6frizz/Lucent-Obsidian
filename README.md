# Lucent Obsidian

A glass bar that replaces the Windows 10 and 11 taskbar (x64). It is the next version of [Lucent](https://github.com/Ayoub-Yone/Lucent), rewritten as one native Rust program: no WebView, no browser engine.

### [Download Lucent Obsidian for Windows](https://github.com/Ayoub-Yone/Lucent-Obsidian/releases/latest)

1. On that page, under **Assets**, click `LucentObsidian_<version>_x64-setup.exe`.
2. Run it. If SmartScreen warns you (the app is not signed), click **More info**, then **Run anyway**.
3. The bar appears at the bottom of the screen. Press **Ctrl + Alt + Shift + R** at any time to get the Windows taskbar back.

[Join the Discord](https://discord.gg/y2U57CQ5CC) · [Support the project on Ko-fi](https://ko-fi.com/ayoubyone)

![The music player pulled off the bar, with live lyrics](docs/player.jpg)

## What it does

- **Music on the bar.** The bar takes the colours of the cover and moves with the sound. Pull the player off the bar to place it anywhere, stretch it, and show the synced lyrics.
- **Volume by scrolling.** Turn the wheel over an app's icon or over the music to change that app's volume only.
- **File Shelf.** Drop files on the bar to keep them one click away.
- **Games.** The bar hides in front of a game and gives its memory back while you play.
- **Your look.** Thirteen themes in glass, stone and plain colours, your own picture or GIF as the Start button or as an app's icon, a bar on any edge and on every screen.
- Pinned and open apps, search, calendar, weather, prayer times, system stats, clipboard history and the other widgets of Lucent.

![The themes of Lucent Obsidian](docs/themes.jpg)

## Coming from Lucent

Press the update button in Lucent's Settings, or run the installer above. Lucent Obsidian takes its place: the old app is uninstalled and your settings, pinned apps, widgets and pictures are copied on the first start. The old data stays in `%APPDATA%\lucent` as a backup.

If you installed Lucent with the `.msi` file, Windows asks for administrator rights to remove it.

The tray apps Windows keeps on its taskbar sit on the bar itself (the overflow ones stay behind the ^ chevron; Settings › Widgets can put everything behind the chevron again), recipes import and export as `.lucent-recipe.json` files (Settings › Modules), and a custom stylesheet can restyle the bar (below).

## Custom CSS

Settings › Advanced › Custom CSS opens `custom.css` (in `%APPDATA%\lucent-obsidian`) in your editor; every save applies to the bar at once. The native bar has no DOM, so selectors do not run: what applies is the design tokens, the `--lb-*` variables, in a `:root` block or as bare declarations. Unknown variables and broken values are ignored, never an error.

```css
:root {
  --lb-surface: rgba(16, 18, 24, 0.55);
  --lb-border: rgba(255, 255, 255, 0.18);
  --lb-accent: #0a84ff;
  --lb-height: 52px;
  --lb-radius: 24px;
}
```

Colours take `#rgb`, `#rrggbb`, `#rrggbbaa`, `rgb()` / `rgba()`, `hsl()` / `hsla()`, `oklch()` and `var(--mine)`; lengths are px. The variables: `--lb-surface`, `--lb-border` (alias `--g-hair`), `--lb-card`, `--lb-card-hover`, `--lb-text`, `--lb-muted`, `--lb-faint`, `--lb-track`, `--lb-menu`, `--lb-accent`, `--lb-shadow` (an alpha), `--lb-height`, `--lb-padding`, `--lb-gap`, `--lb-font`, `--lb-small`, `--lb-radius`.

## Good to know

- Windows 10 or 11, 64-bit. Live glass needs Windows 10 version 2004 or later; older builds keep a frosted surface.
- **Ctrl + Alt + Shift + R** gives the Windows taskbar back at any time.
- Updates: the app checks this repository's releases and installs one only when you ask for it. Each update is checked against a SHA-256 hash and a signature before it runs.
- No telemetry. Your data stays in `%APPDATA%\lucent-obsidian`.
- Lyrics are off by default: turning them on sends the title of the song that plays to [lrclib.net](https://lrclib.net).
- 14 languages, Arabic and Persian right to left.

## Verify the download

Each release's notes give the SHA-256 hash of the installer. To compare:

```powershell
Get-FileHash .\LucentObsidian_*_x64-setup.exe -Algorithm SHA256
```

## Build from source

Requirements: Windows 10 or 11 x64, Rust stable (MSVC), NSIS 3 for the installer.

```powershell
cargo test --workspace
cargo run --release -p lucent-app
powershell -ExecutionPolicy Bypass -File scripts\build-release.ps1
```

The build goes to `C:\BuildCache\lucent-optimized` (see `.cargo/config.toml`).

## Antivirus transparency

An unsigned installer is sometimes flagged by one or two antivirus heuristics. These are the sensitive system APIs the app uses, and why:

| API | Why |
|---|---|
| DXGI desktop duplication, `WDA_EXCLUDEFROMCAPTURE` | The glass shows what is behind the bar. Frames stay in memory, never saved or sent. |
| `SetWinEventHook` | Know which window comes to the front, to hide the bar in front of a fullscreen game. |
| `SetWindowsHookEx` (mouse, keyboard) | The window animation on Minimize, the Windows key and Alt+Tab. Keys are never recorded. |
| `SendInput` | Paste a clipboard item, media keys, the Windows key. |
| `AddClipboardFormatListener` | Clipboard history. Copies from password managers are ignored. |

The app never reads or writes another program's memory and injects no code.

## License

[MIT](LICENSE). See [CREDITS.md](CREDITS.md).
