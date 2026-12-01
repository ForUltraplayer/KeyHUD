[한국어](README.md) | English

<p align="center">
  <img src="assets/icon.png" width="110" height="110" alt="KeyHUD Icon" />
</p>

<h1 align="center">KeyHUD</h1>

<p align="center">
  <strong>Lightweight GPU-accelerated real-time keyboard and mouse overlay for Windows (Rust)</strong>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Language-Rust-orange?logo=rust" alt="Rust" />
  <img src="https://img.shields.io/badge/Renderer-Direct2D%20%2B%20DirectComposition-0078D4?logo=windows" alt="Direct2D" />
  <img src="https://img.shields.io/badge/UI-egui-4A90E2" alt="egui" />
  <img src="https://img.shields.io/badge/Platform-Windows%2010%2F11%20x64-blue" alt="Windows" />
  <img src="https://img.shields.io/badge/License-MIT-green" alt="MIT License" />
</p>

---

## About

**KeyHUD** is a lightweight real-time keyboard and mouse overlay for Windows, written from scratch in Rust for gameplay, streaming, rhythm game analysis and input demonstrations.

- **GPU-native transparent overlay**: a `Direct3D 11 + Direct2D 1.1 + DirectWrite + DirectComposition` pipeline composites directly on the GPU without CPU bitmap copies. When there is no input, rendering stops entirely (**idle 0 fps power saving**).
- **Visual keyboard canvas editor**: instead of typing numbers, you **drag to move, resize with handles, snap to a grid and align multiple selections** on an `egui` canvas.
- **Game and anti-cheat friendly input engine**: switch at runtime between four backends, `Raw Input`, `Raw Input + Hook`, `fast polling (GetAsyncKeyState, 500 Hz)` and `LL Hook`. The one-click **restart as administrator** button lets the overlay capture input over games running with administrator rights.
- **Single executable (~5 MB)**: runs from one `keyhud.exe`, with no external runtime or WebView to install.

---

## Features

### 1. Visual key layout editor (`키 배치` tab)
- **Interactive canvas**: click to select keys, drag to move, drag the bottom-right handle to resize, grid snap (`4~32px`), zoom (`0.5x~2.0x`), `Shift+click` multi-select alignment (left / top / even horizontal spacing / same size)
- **Quick key registration**: in `연속 키보드 추가` (continuous keyboard add) mode, press keys one after another to place them, plus one-click add for the five mouse buttons (`LMB`, `RMB`, `MMB`, `MB4`, `MB5`)
- **6 built-in layout presets**: `WASD + Space`, `FPS`, `Rhythm 4K (DFJK)`, `Rhythm 7K`, `Arrow keys + Z X`, `AOS (QWER)`
- **Layout modes**: `free canvas` and `automatic single row`
- **Live inspector**: rebind the detected key, label, size presets (`1U` / `Shift` / `Space` / `mouse`), text / idle / pressed colors per key or for all keys, duplicate / delete

### 2. GPU animation, history track and live KPS chart (`스타일 & 테마`, `트랙 & 통계` tabs)
- **Smoothstep color easing**: separate press and release times (default 80 ms / 100 ms), continuous interpolation even during very fast tapping
- **Three-layer glow**: outer soft glow, middle glow and inner highlight border (adjustable intensity)
- **History track**: note bars that grow from the bottom while a key is held and rise at a constant speed and fade out after release (clamped at the top of the screen, top-aligned per key)
- **Stats boxes and BPM analysis**: per-key Total / KPS, plus separate total, KPS and BPM boxes (8th / 16th / 32nd / 64th notes, 0~100 ms window for merging simultaneous presses)
- **Separate KPS chart overlay**: line / scatter / bar chart, gradient fill, smoothed dynamic Y axis, automatic snapping below the overlay
- **16 built-in themes and custom theme editing**: apply with one click from a responsive card grid that wraps to the window width, and edit colors live

### 3. Game-compatible input engine and profiles (`프로필 & 일반` tab)
- **Four input backends**:
  - **Raw Input (recommended)**: receives input directly from the Windows HID driver (no IME `VK_PROCESSKEY` issue, no LL hook installed)
  - **Raw Input + Hook (hybrid)**: detects hardware keys and virtual / macro input at the same time
  - **Fast polling (`GetAsyncKeyState`, 500 Hz)**: for anti-cheat games that block even hooks and Raw Input
  - **LL Hook only**: the traditional `WH_KEYBOARD_LL` / `WH_MOUSE_LL` approach
- **Administrator detection and one-click restart**: when a game runs as administrator and UIPI blocks input, press the `▲ 관리자 실행` (run as administrator) button at the top to elevate
- **Per-game profiles** (`profiles/*.json`) and **per-second KPS / Total JSON recording** (`records/*.json`)
- **Per-Monitor DPI V2** support for high-DPI monitors, and automatic recovery from GPU device loss

---

## Controls and global hotkeys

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

> All global hotkeys and the single recording start/stop key can be changed or cleared in the `프로필 & 일반` tab.

The application UI is in Korean. Tab and button names above are given in Korean with an English description.

---

## Build and run

### Requirements
- Windows 10 / 11 (x64)
- [Rust toolchain](https://rustup.rs/) (`x86_64-pc-windows-msvc`) and Visual Studio C++ Build Tools

### Build
```powershell
git clone https://github.com/ForUltraplayer/KeyHUD.git
cd KeyHUD
cargo build --release
```

The build produces a single executable:
```powershell
.\target\release\keyhud.exe
```

### Files created at runtime (in the same folder as the `.exe`)
- `keyhud_config.json` — main settings and per-key press counts (saved automatically, replaced atomically)
- `profiles/<profile name>.json` — saved per-game profiles
- `records/KeyHUD_Recording_YYYYMMDD_HHMMSS.json` — recorded per-second KPS / input data

---

## Project structure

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
    │   ├── d2d.rs           # Direct3D11 + Direct2D 1.1 + DirectWrite + DirectComposition
    │   ├── anim.rs          # Smoothstep continuous easing interpolator
    │   ├── display.rs       # Main key overlay (three-layer glow, history track, stats boxes)
    │   └── chart.rs         # Live KPS chart overlay (line / scatter / bar)
    └── ui/
        ├── mod.rs           # egui settings window, Korean system font loader, responsive docked panels
        ├── canvas.rs        # Visual keyboard canvas editor and property inspector
        ├── style_tab.rs     # Appearance, animation and responsive theme preset grid
        ├── track_tab.rs     # History track, stats boxes and KPS chart settings
        └── general_tab.rs   # Profiles, input backend, administrator rights, hotkeys, recording
```

---

## When key input is not detected in a game

1. **Games running as administrator**: press the **`▲ 관리자 실행`** (run as administrator) button at the top right of the settings window to restart KeyHUD with administrator rights. (Under the Windows UIPI policy, an overlay running with normal rights cannot receive input from a game running as administrator.)
2. **Games with strict anti-cheat**: in `프로필 & 일반` → `입력 감지 방식` (input detection method), switch to **`고속 폴링 (안티치트 대응)`** (fast polling, anti-cheat mode).

---

## License and credits

- **License**: [MIT License](LICENSE)
- **Inspired by**: [RakNib/KeyState](https://github.com/RakNib/KeyState) (MIT License) — KeyHUD is a new Rust implementation inspired by its key input detection and its Smoothstep glow and history track concepts.
