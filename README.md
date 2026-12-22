<p align="center">
  <img src="assets/icon.png" alt="KeyHUD" width="96" height="96">
</p>

<h1 align="center">KeyHUD</h1>

<p align="center">
  <strong>초경량 GPU 가속 Windows 키보드 · 마우스 실시간 오버레이 (Rust)</strong>
</p>

<p align="center">
  <a href="https://github.com/ForUltraplayer/KeyHUD/releases/latest"><img src="https://img.shields.io/github/v/release/ForUltraplayer/KeyHUD?label=Release&color=22c55e" alt="Latest Release"></a>
  <img src="https://img.shields.io/badge/Platform-Windows%2010%2F11%20x64-0078D4" alt="Windows 10/11 x64">
  <img src="https://img.shields.io/badge/Language-Rust-orange" alt="Rust">
  <img src="https://img.shields.io/badge/Renderer-Direct2D%20%2B%20DirectComposition-4A90E2" alt="Direct2D + DirectComposition">
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-blue" alt="MIT License"></a>
</p>

<p align="center">
  한국어 · <a href="README.en.md">English</a><br>
  <a href="#특징">특징</a> ·
  <a href="#설치">설치</a> ·
  <a href="#빠른-시작">빠른 시작</a> ·
  <a href="#세부-레퍼런스">세부 레퍼런스</a> ·
  <a href="#소스에서-빌드">빌드</a> ·
  <a href="#라이선스">라이선스</a>
</p>

---

게임 플레이, 스트리밍, 리듬게임 분석, 키 입력 시연을 위해 Rust로 처음부터 작성한 초경량 Windows 실시간 키보드 · 마우스 오버레이입니다.

`Direct3D 11 + Direct2D 1.1 + DirectWrite + DirectComposition` 파이프라인으로 CPU 비트맵 복사 없이 GPU에서 직접 합성하며, 외부 런타임이나 WebView 없이 **단일 실행 파일(`keyhud.exe`, 약 5 MB)**로 바로 실행됩니다.

> [!TIP]
> **게임에서 키 입력이 안 잡힐 때**:
> - **관리자 권한 게임**: Windows UIPI 정책상 일반 권한 오버레이는 관리자 권한 게임의 입력을 받지 못합니다. 설정 창 우상단의 **`▲ 관리자 실행`** 버튼으로 관리자 권한 재실행을 하세요.
> - **특수 안티치트 게임**: `프로필 & 일반` → `입력 감지 방식`에서 **`고속 폴링 (안티치트 대응)`**(`GetAsyncKeyState`, 500 Hz)으로 전환하세요.

## 특징

- **GPU 네이티브 투명 오버레이 & 유휴 0 fps 절전**: GPU에서 직접 합성해 CPU 복사 오버헤드가 없고, 입력이 없는 유휴 상태에서는 렌더링을 멈춰 자원을 아낍니다. Per-Monitor DPI V2와 GPU Device Lost 자동 복구를 지원합니다.
- **비주얼 키보드 캔버스 에디터 (`egui`)**: 숫자 입력 대신 캔버스 위에서 키를 드래그 이동 · 핸들 리사이즈 · 그리드 스냅(`4~32px`) · 줌(`0.5x~2.0x`) · `Shift+클릭` 다중 선택 정렬할 수 있습니다. 6종 기본 레이아웃 프리셋과 연속 키보드 추가 · 마우스 5버튼 원클릭 등록을 제공합니다.
- **Smoothstep 애니메이션 · 히스토리 트랙 · KPS 차트**: 누름/뗌 개별 이징(기본 80 ms / 100 ms), 3단 글로우, 상승 페이드아웃 히스토리 트랙, Total/KPS/BPM 통계 박스, 별도 KPS 실시간 차트(꺾은선/산점도/막대), 16종 내장 테마를 지원합니다.
- **4종 실시간 입력 백엔드**: `Raw Input`(권장), `Raw Input + Hook`, `고속 폴링(GetAsyncKeyState 500 Hz)`, `LL Hook` 4가지 감지 방식을 실행 중 자유롭게 전환할 수 있습니다.
- **프로필 & 입력 기록 녹화**: 게임별 프로필(`profiles/*.json`) 저장 · 전환과 초당 KPS/Total JSON 녹화(`records/*.json`)를 지원하며, 모든 설정은 `.exe`와 같은 폴더에 원자적으로 저장됩니다.

## 설치

1. [GitHub Releases](https://github.com/ForUltraplayer/KeyHUD/releases/latest)에서 `keyhud.exe` 또는 `KeyHUD-Windows-x64.zip`을 내려받습니다.
2. 원하는 폴더에 두고 `keyhud.exe`를 바로 실행합니다(별도 설치 · 런타임 불필요).

실행하면 `.exe`와 같은 폴더에 아래 파일과 디렉터리가 자동으로 생성됩니다.

- `keyhud_config.json` — 메인 설정 및 키별 누적 카운트 (자동 저장, 원자적 교체)
- `profiles/<프로필명>.json` — 게임별 저장 프로필
- `records/KeyHUD_Recording_YYYYMMDD_HHMMSS.json` — 녹화된 초당 KPS/입력 기록

## 빠른 시작

오버레이를 실행한 뒤 마우스와 글로벌 단축키로 바로 조작할 수 있습니다. 모든 글로벌 단축키와 녹화 시작/중지 단일 키는 `프로필 & 일반` 탭에서 자유롭게 변경하거나 해제할 수 있습니다.

| 동작 / 단축키 | 설명 |
|---|---|
| **오버레이 키 박스 드래그** | 오버레이 창 위치 이동 (투명 빈 공간은 클릭 통과) |
| **오버레이 / 트레이 우클릭** | 팝업 메뉴 (설정 열기 / 오버레이 토글 / 카운트 초기화 / 관리자 재실행 / 종료) |
| **트레이 좌클릭** | 설정 창 열기 |
| **설정 창 `X` 버튼** | 앱 종료 없이 시스템 트레이로 최소화 |
| `Ctrl + Shift + K` | 설정 창 열기 |
| `Ctrl + Shift + M` | 오버레이 표시 / 숨김 |
| `Ctrl + Shift + N` / `P` | 다음 / 이전 테마 프리셋 전환 |
| `Ctrl + Shift + H` | 히스토리 트랙 표시 토글 |
| `Ctrl + Shift + U` | 실시간 KPS 차트 표시 토글 |

## 세부 레퍼런스

<details>
<summary><strong>상세 기능 (비주얼 에디터 · 애니메이션 & 차트 · 입력 엔진 4종)</strong></summary>

#### 1. 비주얼 키 배치 에디터 (`키 배치` 탭)
- **인터랙티브 캔버스**: 키 클릭 선택, 드래그 이동, 우하단 핸들 드래그 리사이즈, 그리드 스냅(`4~32px`), 줌(`0.5x~2.0x`), `Shift+클릭` 다중 선택 정렬(좌측/상단/가로 균등/크기 통일)
- **빠른 키 등록**: `연속 키보드 추가` 모드로 키를 눌러 연속 배치 + 마우스 5버튼(`LMB`, `RMB`, `MMB`, `MB4`, `MB5`) 원클릭 추가
- **6종 기본 레이아웃 프리셋**: `WASD + Space`, `FPS`, `리듬게임 4K (DFJK)`, `리듬게임 7K`, `방향키 + Z X`, `AOS (QWER)`
- **배치 모드 전환**: `자유 캔버스` ↔ `자동 가로 1줄`
- **실시간 인스펙터**: 선택 키의 감지 키 재지정, 라벨, 크기 프리셋(`1U`/`Shift`/`Space`/`마우스`), 글자/기본/눌림 색상 개별 또는 일괄 적용, 복제/삭제

#### 2. GPU 애니메이션 · 히스토리 트랙 · 실시간 KPS 차트 (`스타일 & 테마`, `트랙 & 통계` 탭)
- **Smoothstep 색상 이징**: 누름/뗌 시간 개별 조절(기본 80 ms / 100 ms), 초고속 연타 시에도 끊김 없는 연속 보간
- **3단 글로우 효과**: 외곽 소프트 글로우 + 중간 글로우 + 내부 하이라이트 테두리(강도 조절 가능)
- **히스토리 트랙**: 누르는 동안 바닥에서 성장하고 떼는 순간 일정 속도로 상승하며 페이드아웃되는 노트 트랙(화면 상단 클램핑 및 키별 상단 정렬)
- **통계 박스 & BPM 분석**: 개별 키 Total/KPS, 별도 합계 · KPS · BPM 박스(8/16/32/64분음표, 동시 입력 병합 시간 0~100 ms)
- **별도 KPS 차트 오버레이**: 꺾은선 / 산점도 / 막대 차트, 그라데이션 채우기, 동적 Y축 스무딩, 오버레이 하단 자동 스냅
- **16종 내장 테마 + 커스텀 테마 편집**: 창 폭에 맞춰 자동 줄바꿈되는 반응형 카드 그리드에서 원클릭 적용 및 실시간 색상 편집

#### 3. 게임 호환 입력 엔진 & 프로필 (`프로필 & 일반` 탭)
- **Raw Input (권장)**: Windows HID 드라이버 직접 수신 (IME `VK_PROCESSKEY` 문제 없음, LL 훅 미설치)
- **Raw Input + Hook (하이브리드)**: 하드웨어 키 + 가상/매크로 입력 동시 감지
- **고속 폴링 (`GetAsyncKeyState`, 500 Hz)**: 훅과 Raw Input까지 제한하는 특수 안티치트 게임 대응
- **LL Hook 단독**: 전통적인 `WH_KEYBOARD_LL` / `WH_MOUSE_LL` 방식
- **관리자 권한 자동 감지 & 원클릭 재실행**: UIPI로 입력이 차단될 때 상단 `▲ 관리자 실행` 버튼으로 승격
- **프로필 · 녹화**: 게임별 프로필(`profiles/*.json`) 및 초당 KPS/Total JSON 녹화(`records/*.json`)
- **디스플레이 안정성**: Per-Monitor DPI V2 고해상도 모니터 대응 및 GPU Device Lost 자동 복구

</details>

<details>
<summary><strong>프로젝트 구조</strong></summary>

```text
KeyHUD/
├── Cargo.toml
├── build.rs                 # Windows .exe 아이콘 및 메타데이터 리소스 임베딩
├── .github/workflows/
│   └── release.yml          # 태그 푸시 시 keyhud.exe 자동 빌드 & 릴리스 업로드
├── assets/
│   ├── icon.ico             # 멀티 해상도(16~256px) 앱/트레이 아이콘
│   ├── icon.png             # 256px 아이콘 이미지
│   └── icon_64.rgba         # 설정 창 타이틀바용 임베딩 RGBA 데이터
└── src/
    ├── main.rs              # 진입점, DPI V2 초기화, 스레드 오케스트레이션
    ├── state.rs             # Lock-free 입력 Atomic 미러, 공유 상태, 비동기 녹화 저장
    ├── config/
    │   ├── mod.rs           # AppConfig, KeyConfig, InputMode, 레이아웃 크기 계산
    │   ├── presets.rs       # 6종 키보드 프리셋 & 16종 테마 프리셋
    │   └── storage.rs       # 설정/프로필 검증 및 원자적 JSON 저장/로드
    ├── input/
    │   ├── hook.rs          # Raw Input, 동적 LL 훅, 500 Hz 폴러, 트레이, 단축키, UAC 승격
    │   ├── keycode.rs       # Windows VK 코드 ↔ 표시 라벨 매핑
    │   └── state.rs         # KeyStateManager (Total, KPS, BPM, PressStamp)
    ├── overlay/
    │   ├── mod.rs           # GPU 렌더 루프, 프레임 페이싱, 유휴 0 fps 절전, Device Lost 복구
    │   ├── d2d.rs           # Direct3D 11 + Direct2D 1.1 + DirectWrite + DirectComposition
    │   ├── anim.rs          # Smoothstep 연속 이징 보간기
    │   ├── display.rs       # 메인 키 오버레이 (3단 글로우, 히스토리 트랙, 통계 박스)
    │   └── chart.rs         # 실시간 KPS 차트 오버레이 (꺾은선/산점도/막대)
    └── ui/
        ├── mod.rs           # egui 설정 창, 한글 시스템 폰트 로더, 반응형 도킹 패널
        ├── canvas.rs        # 비주얼 키보드 캔버스 에디터 & 속성 인스펙터
        ├── style_tab.rs     # 외형 · 애니메이션 & 반응형 테마 프리셋 그리드
        ├── track_tab.rs     # 히스토리 트랙 · 통계 박스 · KPS 차트 설정
        └── general_tab.rs   # 프로필 · 입력 백엔드 · 관리자 권한 · 단축키 · 녹화
```

</details>

## 소스에서 빌드

Windows 10/11 (x64), [Rust 툴체인](https://rustup.rs/) (`x86_64-pc-windows-msvc`), Visual Studio C++ Build Tools가 필요합니다.

```powershell
git clone https://github.com/ForUltraplayer/KeyHUD.git
cd KeyHUD
cargo build --release
# 결과물: .\target\release\keyhud.exe
```

## 라이선스

- **License**: [MIT License](LICENSE)
- **Inspired by**: [RakNib/KeyState](https://github.com/RakNib/KeyState) (MIT License) — 키 입력 감지와 Smoothstep 글로우 · 히스토리 트랙 컨셉에서 영감을 받아 Rust로 새롭게 구현했습니다.
