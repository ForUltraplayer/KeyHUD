<p align="center">
  <img src="assets/icon.png" alt="KeyHUD" width="96" height="96">
</p>

<h1 align="center">KeyHUD</h1>

<p align="center">
  <strong>Lightweight GPU-accelerated real-time keyboard and mouse overlay for Windows (Rust)</strong>
</p>

<p align="center">
  <a href="https://github.com/ForUltraplayer/KeyHUD/releases/latest"><img src="https://img.shields.io/github/v/release/ForUltraplayer/KeyHUD?label=Release&color=22c55e" alt="Latest Release"></a>
  <img src="https://img.shields.io/badge/Platform-Windows%2010%2F11%20x64-0078D4" alt="Windows 10/11 x64">
  <img src="https://img.shields.io/badge/Language-Rust-orange" alt="Rust">
  <img src="https://img.shields.io/badge/Renderer-Direct2D%20%2B%20DirectComposition-4A90E2" alt="Direct2D + DirectComposition">
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-blue" alt="MIT License"></a>
</p>

<p align="center">
  <a href="README.md">한국어</a> · English<br>
  <a href="#highlights">Highlights</a> ·
  <a href="#installation">Installation</a> ·
  <a href="#quick-start">Quick Start</a> ·
  <a href="#reference">Reference</a> ·
  <a href="#building-from-source">Build</a> ·
  <a href="#license">License</a>
</p>

---

KeyHUD is a lightweight real-time keyboard and mouse overlay for Windows, written from scratch in Rust for gameplay, streaming, rhythm game analysis, and input demonstrations.

A `Direct3D 11 + Direct2D 1.1 + DirectWrite + DirectComposition` pipeline composites directly on the GPU without CPU bitmap copies, shipped as a **single ~5 MB executable (`keyhud.exe`)** with no external runtime or WebView required.

> [!TIP]
> **When key input is not detected in a game**:
> - **Games running as administrator**: Under Windows UIPI, a standard overlay cannot receive input from an elevated game. Click **`▲ 관리자 실행`** (run as administrator) at the top right of the settings window to restart elevated.
> - **Games with strict anti-cheat**: Under `프로필 & 일반` → `입력 감지 방식` (input detection method), switch to **`고속 폴링 (안티치트 대응)`** (`GetAsyncKeyState`, 500 Hz).
>
> The application UI is in Korean; Korean tab and button labels below are paired with English descriptions.

## Highlights

- **GPU-native transparent overlay & idle 0 fps**: Composites directly on the GPU and stops rendering entirely when idle. Supports Per-Monitor DPI V2 and automatic recovery from GPU device loss.
- **Visual keyboard canvas editor (`egui`)**: Drag to move, resize with handles, snap to a grid (`4–32px`), zoom (`0.5x–2.0x`), and align multiple keys with `Shift+click`. Includes 6 layout presets, continuous key-add mode, and one-click add for 5 mouse buttons.
- **Smoothstep easing, history track & live KPS chart**: Separate press/release easing (default 80 ms / 100 ms), three-layer glow, rising fade-out history track, Total/KPS/BPM stats boxes, a separate KPS chart overlay (line / scatter / bar), and 16 built-in themes.
- **4 swappable input backends**: Switch live between `Raw Input` (recommended), `Raw Input + Hook`, `fast polling (GetAsyncKeyState, 500 Hz)`, and `LL Hook`.
- **Profiles & JSON input recording**: Save per-game profiles (`profiles/*.json`) and record per-second KPS/Total data (`records/*.json`), stored atomically alongside the executable.

## Installation

1. Download `keyhud.exe` or `KeyHUD-Windows-x64.zip` from [GitHub Releases](https://github.com/ForUltraplayer/KeyHUD/releases/latest).
2. Place it in any folder and run `keyhud.exe` directly (no installer or external runtime required).

At runtime, KeyHUD creates these files and folders next to `.exe`:

- `keyhud_config.json` — main settings and per-key press counts (auto-saved, replaced atomically)
- `profiles/<profile name>.json` — saved per-game profiles
- `records/KeyHUD_Recording_YYYYMMDD_HHMMSS.json` — recorded per-second KPS / input data

## Quick Start

Control the overlay directly with the mouse or global hotkeys. Every global hotkey and the single recording start/stop key can be changed or cleared in the `프로필 & 일반` tab.

| Action / hotkey | Description |
|---|---|
| **Drag an overlay key box** | Move the overlay window (clicks pass through transparent areas) |
| **Right-click the overlay / tray icon** | Popup menu (open settings / toggle overlay / reset counts / restart as administrator / exit) |
| **Left-click the tray icon** | Open the settings window |
| **Settings window `X` button** | Minimize to the system tray without exiting |
| `Ctrl + Shift + K` | Open the settings window |
| `Ctrl + Shift + M` | Show / hide the overlay |
| `Ctrl + Shift + N` / `P` | Next / previous theme preset |
| `Ctrl + Shift + H` | Toggle the history track |
| `Ctrl + Shift + U` | Toggle the live KPS chart |

## Reference

<details>
<summary><strong>Detailed features (editor, animation &amp; chart, 4 input engines)</strong></summary>

#### 1. Visual key layout editor (`키 배치` tab)
- **Interactive canvas**: click to select keys, drag to move, drag the bottom-right handle to resize, grid snap (`4~32px`), zoom (`0.5x~2.0x`), `Shift+click` multi-select alignment (left / top / even horizontal spacing / same size)
- **Quick key registration**: in `연속 키보드 추가` (continuous keyboard add) mode, press keys sequentially to place them, plus one-click add for five mouse buttons (`LMB`, `RMB`, `MMB`, `MB4`, `MB5`)
- **6 built-in layout presets**: `WASD + Space`, `FPS`, `Rhythm 4K (DFJK)`, `Rhythm 7K`, `Arrow keys + Z X`, `AOS (QWER)`
- **Layout modes**: `free canvas` and `automatic single row`
- **Live inspector**: rebind the detected key, label, size presets (`1U` / `Shift` / `Space` / `mouse`), text / idle / pressed colors per key or across all keys, duplicate / delete

#### 2. GPU animation, history track & live KPS chart (`스타일 & 테마`, `트랙 & 통계` tabs)
- **Smoothstep color easing**: separate press and release times (default 80 ms / 100 ms), continuous interpolation even during rapid tapping
- **Three-layer glow**: outer soft glow, middle glow, and inner highlight border (adjustable intensity)
- **History track**: note bars that grow from the bottom while a key is held, then rise at a constant speed and fade out on release (clamped at the top of the screen, top-aligned per key)
- **Stats boxes & BPM analysis**: per-key Total / KPS, plus separate total, KPS, and BPM boxes (8th / 16th / 32nd / 64th notes, 0~100 ms simultaneous-press merge window)
- **Separate KPS chart overlay**: line / scatter / bar chart, gradient fill, smoothed dynamic Y axis, automatic snapping below the overlay
- **16 built-in themes + custom theme editing**: apply with one click from a responsive card grid that wraps to the window width, and edit colors live

#### 3. Game-compatible input engine & profiles (`프로필 & 일반` tab)
- **Raw Input (recommended)**: receives input directly from the Windows HID driver (no IME `VK_PROCESSKEY` issue, no LL hook installed)
- **Raw Input + Hook (hybrid)**: detects hardware keys and virtual / macro input together
- **Fast polling (`GetAsyncKeyState`, 500 Hz)**: for anti-cheat games that block hooks and Raw Input
- **LL Hook only**: traditional `WH_KEYBOARD_LL` / `WH_MOUSE_LL` method
- **Administrator detection & one-click restart**: elevate with `▲ 관리자 실행` when UIPI blocks input from an elevated game
- **Profiles & recording**: per-game profiles (`profiles/*.json`) and per-second KPS / Total JSON recording (`records/*.json`)
- **Display stability**: Per-Monitor DPI V2 support and automatic recovery from GPU device loss

</details>

<details>
<summary><strong>Project structure</strong></summary>

```text
KeyHUD/
├── Cargo.toml
├── build.rs                 # Embeds the Windows .exe icon and metadata resources
├── .github/workflows/
│   └── release.yml          # Builds keyhud.exe and uploads a release on tag push
├── assets/
│   ├── icon.ico             # Multi-resolution (16~256px) app / tray icon
│   ├── icon.png             # 256px icon image
│   └── icon_64.rgba         # Embedded RGBA data for the settings window title bar
└── src/
    ├── main.rs              # Entry point, DPI V2 setup, thread orchestration
    ├── state.rs             # Lock-free input atomic mirrors, shared state, async recording save
    ├── config/
    │   ├── mod.rs           # AppConfig, KeyConfig, InputMode, layout size calculation
    │   ├── presets.rs       # 6 keyboard presets and 16 theme presets
    │   └── storage.rs       # Config / profile validation and atomic JSON save / load
    ├── input/
    │   ├── hook.rs          # Raw Input, dynamic LL hooks, 500 Hz poller, tray, hotkeys, UAC elevation
    │   ├── keycode.rs       # Windows VK code to display label mapping
    │   └── state.rs         # KeyStateManager (Total, KPS, BPM, PressStamp)
    ├── overlay/
    │   ├── mod.rs           # GPU render loop, frame pacing, idle 0 fps, device-lost recovery
    │   ├── d2d.rs           # Direct3D 11 + Direct2D 1.1 + DirectWrite + DirectComposition
    │   ├── anim.rs          # Smoothstep continuous easing interpolator
    │   ├── display.rs       # Main key overlay (three-layer glow, history track, stats boxes)
    │   └── chart.rs         # Live KPS chart overlay (line / scatter / bar)
    └── ui/
        ├── mod.rs           # egui settings window, Korean system font loader, responsive docked panels
        ├── canvas.rs        # Visual keyboard canvas editor and property inspector
        ├── style_tab.rs     # Appearance, animation, and responsive theme preset grid
        ├── track_tab.rs     # History track, stats boxes, and KPS chart settings
        └── general_tab.rs   # Profiles, input backend, administrator rights, hotkeys, recording
```

</details>

## Building from Source

Requires Windows 10/11 (x64), the [Rust toolchain](https://rustup.rs/) (`x86_64-pc-windows-msvc`), and Visual Studio C++ Build Tools.

```powershell
git clone https://github.com/ForUltraplayer/KeyHUD.git
cd KeyHUD
cargo build --release
# Output: .\target\release\keyhud.exe
```

## License

- **License**: [MIT License](LICENSE)
- **Inspired by**: [RakNib/KeyState](https://github.com/RakNib/KeyState) (MIT License) — KeyHUD is a new Rust implementation inspired by its key input detection and its Smoothstep glow and history track concepts.
