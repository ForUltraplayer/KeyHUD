pub mod canvas;
pub mod general_tab;
pub mod style_tab;
pub mod track_tab;

use crate::input::hook::{is_running_as_admin, post_reregister_raw_input, relaunch_as_admin};
use crate::input::keycode::vk_to_label;
use crate::state::{CaptureMode, SharedState};
use crate::ui::canvas::CanvasEditor;
use crate::ui::general_tab::{set_hotkey_slot, GeneralTabState};
use eframe::egui;
use egui::{Color32, FontData, FontDefinitions, FontFamily, RichText};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, WPARAM};
use windows::Win32::System::Threading::{GetCurrentProcessId, INFINITE};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, DispatchMessageW, EnumWindows, GetWindowPlacement, GetWindowTextW,
    GetWindowThreadProcessId, MsgWaitForMultipleObjectsEx, PeekMessageW, SendMessageW,
    SetWindowPlacement, TranslateMessage, HICON, ICON_BIG, ICON_SMALL, MSG, MWMO_INPUTAVAILABLE,
    PM_REMOVE, QS_ALLINPUT, SW_HIDE, SW_SHOWMAXIMIZED, WINDOWPLACEMENT, WM_GETICON, WM_SETICON,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Layout,
    Style,
    Track,
    General,
}

/// 설정 창을 닫았다 다시 열어도 유지되는 UI 상태
pub struct SettingsApp {
    state: Arc<SharedState>,
    tab: Tab,
    canvas: CanvasEditor,
    general: GeneralTabState,
    hwnd_captured: bool,
    raw_input_reregister_frames: u8,
    /// 직전에 닫은 창의 위치·크기와 egui 위젯 상태(패널 폭, 스크롤 위치)
    last_placement: Option<WINDOWPLACEMENT>,
    last_widget_data: egui::util::IdTypeMap,
}

impl SettingsApp {
    pub fn new(state: Arc<SharedState>) -> Self {
        let mut canvas = CanvasEditor::default();
        if let Some(first_id) = state.config.read().keys.first().map(|k| k.id) {
            canvas.select_only(first_id);
        }

        Self {
            state,
            tab: Tab::Layout,
            canvas,
            general: GeneralTabState::default(),
            hwnd_captured: false,
            raw_input_reregister_frames: 2,
            last_placement: None,
            last_widget_data: Default::default(),
        }
    }

    fn on_window_created(&mut self, ctx: &egui::Context) {
        install_korean_fonts(ctx);
        configure_modern_visuals(ctx);
        ctx.data_mut(|d| *d = std::mem::take(&mut self.last_widget_data));

        *self.state.egui_ctx.lock() = Some(ctx.clone());

        // [C-1] eframe/winit 윈도우 초기화 직후 키보드 Raw Input 타겟을 호스트 창으로 재등록
        post_reregister_raw_input(&self.state);
        self.raw_input_reregister_frames = 2;
        self.hwnd_captured = false;
    }

    fn on_window_closing(&mut self) {
        if let Some(ctx) = self.state.egui_ctx.lock().take() {
            self.last_widget_data = ctx.data(|d| d.clone());
        }
        let hwnd = self.state.settings_hwnd.swap(0, Ordering::AcqRel);
        let hwnd = HWND(hwnd as *mut core::ffi::c_void);
        let mut placement = WINDOWPLACEMENT {
            length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        if unsafe { GetWindowPlacement(hwnd, &mut placement) }.is_ok() {
            // 첫 프레임을 그린 뒤 eframe이 창을 표시하므로, 최대화가 아니면 위치·크기만 복원
            if placement.showCmd != SW_SHOWMAXIMIZED.0 as u32 {
                placement.showCmd = SW_HIDE.0 as u32;
            }
            self.last_placement = Some(placement);
        }
        // eframe은 창에 지정한 큰·작은 아이콘을 해제하지 않아 창을 다시 열 때마다 쌓이므로 직접 해제한다.
        // 큰 아이콘이 없으면 작은 아이콘은 winit이 만든 것이고 winit이 해제한다
        unsafe {
            if SendMessageW(hwnd, WM_GETICON, WPARAM(ICON_BIG as usize), LPARAM(0)).0 != 0 {
                for kind in [ICON_BIG, ICON_SMALL] {
                    let icon = SendMessageW(hwnd, WM_SETICON, WPARAM(kind as usize), LPARAM(0));
                    let _ = DestroyIcon(HICON(icon.0 as *mut core::ffi::c_void));
                }
            }
        }
    }

    fn process_captured_inputs(&mut self) {
        let events: Vec<(CaptureMode, u32)> = {
            let mut q = self.state.captured_events.lock();
            q.drain(..).collect()
        };
        if events.is_empty() {
            return;
        }
        let mut changed = false;
        for (mode, vk) in events {
            match mode {
                CaptureMode::ContinuousKeyboard | CaptureMode::AddSingleAny => {
                    let mut cfg = self.state.config.write();
                    self.canvas.add_key_to_config(&mut cfg, vk);
                    changed = true;
                }
                CaptureMode::RebindKey(id) => {
                    let mut cfg = self.state.config.write();
                    if let Some(k) = cfg.keys.iter_mut().find(|k| k.id == id) {
                        k.vk = vk;
                        k.label = vk_to_label(vk);
                        changed = true;
                    }
                }
                CaptureMode::HotkeySlot(slot) => {
                    set_hotkey_slot(&self.state, slot, vk);
                }
            }
        }
        if changed {
            self.state.mark_config_changed();
        }
    }
}

/// [L-5] 현재 프로세스 PID + 제목이 모두 일치하는 윈도우만 찾아 설정 창 HWND 안전 획득
fn find_own_settings_hwnd() -> isize {
    struct SearchCtx {
        target_pid: u32,
        found: isize,
    }
    unsafe extern "system" fn enum_proc(hwnd: HWND, lp: LPARAM) -> BOOL {
        let ctx = &mut *(lp.0 as *mut SearchCtx);
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == ctx.target_pid {
            let mut buf = [0u16; 128];
            let len = GetWindowTextW(hwnd, &mut buf) as usize;
            if len > 0 {
                let title = String::from_utf16_lossy(&buf[..len]);
                if title == "KeyHUD 설정" {
                    ctx.found = hwnd.0 as isize;
                    return BOOL(0);
                }
            }
        }
        BOOL(1)
    }

    let mut ctx = SearchCtx {
        target_pid: unsafe { GetCurrentProcessId() },
        found: 0,
    };
    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(&mut ctx as *mut SearchCtx as isize));
    }
    ctx.found
}

/// eframe은 창이 닫힐 때 앱 객체를 버리므로, 창마다 새로 만들고 상태는 SettingsApp에 둔다
pub struct SettingsWindow(Rc<RefCell<SettingsApp>>);

impl SettingsWindow {
    pub fn open(cc: &eframe::CreationContext<'_>, app: Rc<RefCell<SettingsApp>>) -> Self {
        app.borrow_mut().on_window_created(&cc.egui_ctx);
        Self(app)
    }
}

impl eframe::App for SettingsWindow {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.0.borrow_mut().update(ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.0.borrow_mut().on_window_closing();
    }
}

/// 설정 창이 닫힌 동안 메인 스레드를 재운다. 창 열기 요청이면 true, 앱 종료 요청이면 false
/// winit의 스레드 창이 남아 있으므로, 시스템 브로드캐스트와 로그오프를 막지 않게 메시지를 계속 처리한다
pub fn wait_for_settings_request(state: &SharedState) -> bool {
    loop {
        if state.should_exit.load(Ordering::Acquire) {
            return false;
        }
        if state.show_settings_req.swap(false, Ordering::AcqRel) {
            return true;
        }
        unsafe {
            MsgWaitForMultipleObjectsEx(
                Some(&[state.settings_wake.raw()]),
                INFINITE,
                QS_ALLINPUT,
                MWMO_INPUTAVAILABLE,
            );
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}

impl SettingsApp {
    fn update(&mut self, ctx: &egui::Context) {
        // [C-1] winit 첫 프레임 이벤트 루프 정착 후 Raw Input 확실하게 재등록
        if self.raw_input_reregister_frames > 0 {
            self.raw_input_reregister_frames -= 1;
            if self.raw_input_reregister_frames == 0 {
                post_reregister_raw_input(&self.state);
            }
        }

        if !self.hwnd_captured {
            let hwnd = find_own_settings_hwnd();
            if hwnd != 0 {
                self.state.settings_hwnd.store(hwnd, Ordering::Release);
                self.hwnd_captured = true;
                // 화면 밖 좌표는 Windows가 보이는 위치로 보정한다
                if let Some(placement) = self.last_placement {
                    unsafe {
                        let _ =
                            SetWindowPlacement(HWND(hwnd as *mut core::ffi::c_void), &placement);
                    }
                }
            }
        }

        // 창 닫기(X) 시 앱은 트레이에 남기고 창만 닫음 + [L-1] 캡처 모드 자동 해제
        if ctx.input(|i| i.viewport().close_requested()) {
            self.state.reset_capture();
            self.state.save_if_dirty(true);
            return;
        }
        // 창이 만들어지는 도중에 들어온 종료 요청은 닫기 명령을 받을 창이 없었으므로 여기서 닫음
        if self.state.should_exit.load(Ordering::Acquire) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }

        if self.state.show_settings_req.swap(false, Ordering::AcqRel) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }

        self.process_captured_inputs();

        // 상단 헤더 & 탭 & 빠른 제어 바 ([UX-7] 모노스페이스 고정폭 FPS로 좌우 흔들림 제거)
        egui::TopBottomPanel::top("top_bar")
            .frame(
                egui::Frame::side_top_panel(&ctx.style())
                    .fill(Color32::from_rgb(22, 24, 31))
                    .inner_margin(egui::Margin::symmetric(12, 8)),
            )
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("KeyHUD")
                            .size(17.0)
                            .strong()
                            .color(Color32::from_rgb(115, 195, 255)),
                    );
                    ui.separator();

                    for (t, label) in [
                        (Tab::Layout, "키 배치"),
                        (Tab::Style, "스타일 & 테마"),
                        (Tab::Track, "트랙 & 통계"),
                        (Tab::General, "프로필 & 일반"),
                    ] {
                        if ui
                            .selectable_label(self.tab == t, RichText::new(label).size(13.5))
                            .clicked()
                        {
                            if self.tab != t {
                                // [L-1] 탭 전환 시 활성 캡처 모드 자동 해제
                                self.state.reset_capture();
                                self.tab = t;
                            }
                        }
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(egui::Button::new("종료").fill(Color32::from_rgb(130, 42, 50)))
                            .clicked()
                        {
                            self.state.request_exit();
                        }

                        let mut changed = false;
                        {
                            let mut cfg = self.state.config.write();
                            if ui.selectable_label(cfg.click_through, "클릭 투과").clicked() {
                                cfg.click_through = !cfg.click_through;
                                changed = true;
                            }
                            if ui.selectable_label(cfg.show_display, "오버레이 ON").clicked() {
                                cfg.show_display = !cfg.show_display;
                                changed = true;
                            }
                        }
                        if changed {
                            self.state.mark_config_changed();
                        }

                        let fps = self.state.last_overlay_fps.load(Ordering::Relaxed);
                        ui.label(
                            RichText::new(format!("GPU {fps:>3}fps"))
                                .small()
                                .monospace()
                                .color(Color32::from_rgb(130, 220, 155)),
                        );

                        if is_running_as_admin() {
                            ui.label(
                                RichText::new("★ 관리자")
                                    .small()
                                    .color(Color32::from_rgb(110, 230, 150)),
                            );
                        } else if ui
                            .add(
                                egui::Button::new("▲ 관리자 실행")
                                    .fill(Color32::from_rgb(150, 95, 30)),
                            )
                            .on_hover_text(
                                "관리자 권한으로 실행 중인 게임 위에서 키 입력이 감지되지 않으면 클릭해 관리자 권한으로 재실행하세요.",
                            )
                            .clicked()
                        {
                            if relaunch_as_admin() {
                                self.state.request_exit();
                            }
                        }
                    });
                });
            });

        // [UX-5] 키 배치 탭은 egui 정식 SidePanel + TopBottomPanel + CentralPanel 도킹으로 완전 반응형 구성
        match self.tab {
            Tab::Layout => {
                egui::TopBottomPanel::top("layout_toolbar")
                    .frame(
                        egui::Frame::side_top_panel(&ctx.style())
                            .fill(Color32::from_rgb(20, 22, 29))
                            .inner_margin(egui::Margin::symmetric(12, 8)),
                    )
                    .show(ctx, |ui| {
                        self.canvas.ui_toolbar(ui, &self.state);
                    });

                egui::SidePanel::right("inspector_panel")
                    .resizable(true)
                    .default_width(275.0)
                    .width_range(235.0..=360.0)
                    .frame(
                        egui::Frame::side_top_panel(&ctx.style())
                            .fill(Color32::from_rgb(19, 21, 28))
                            .inner_margin(egui::Margin::same(10)),
                    )
                    .show(ctx, |ui| {
                        self.canvas.ui_inspector(ui, &self.state);
                    });

                egui::TopBottomPanel::bottom("registered_keys_panel")
                    .frame(
                        egui::Frame::side_top_panel(&ctx.style())
                            .fill(Color32::from_rgb(20, 22, 29))
                            .inner_margin(egui::Margin::symmetric(12, 7)),
                    )
                    .show(ctx, |ui| {
                        self.canvas.ui_registered_keys(ui, &self.state);
                    });

                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::central_panel(&ctx.style())
                            .fill(Color32::from_rgb(15, 17, 23))
                            .inner_margin(egui::Margin::same(10)),
                    )
                    .show(ctx, |ui| {
                        self.canvas.ui_canvas_center(ui, &self.state);
                    });
            }
            Tab::Style | Tab::Track | Tab::General => {
                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::central_panel(&ctx.style())
                            .fill(Color32::from_rgb(17, 19, 25))
                            .inner_margin(egui::Margin::same(12)),
                    )
                    .show(ctx, |ui| match self.tab {
                        Tab::Style => style_tab::ui(ui, &self.state),
                        Tab::Track => track_tab::ui(ui, &self.state),
                        Tab::General => self.general.ui(ui, &self.state),
                        Tab::Layout => {}
                    });
            }
        }

        // [L-1] 불필요한 50ms 상시 리페인트 제거: 일반 탭 녹화 중일 때만 1초마다 경과 시간 갱신
        if self.tab == Tab::General && self.state.recording.lock().active {
            ctx.request_repaint_after(std::time::Duration::from_secs(1));
        }
    }
}

fn install_korean_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let candidates = [
        r"C:\Windows\Fonts\malgun.ttf",
        r"C:\Windows\Fonts\malgunbd.ttf",
        r"C:\Windows\Fonts\gulim.ttc",
        r"C:\Windows\Fonts\NotoSansKR-Regular.ttf",
    ];
    for path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("korean".to_owned(), Arc::new(FontData::from_owned(bytes)));
            if let Some(list) = fonts.families.get_mut(&FontFamily::Proportional) {
                list.insert(0, "korean".to_owned());
            }
            if let Some(list) = fonts.families.get_mut(&FontFamily::Monospace) {
                list.push("korean".to_owned());
            }
            break;
        }
    }
    ctx.set_fonts(fonts);
}

fn configure_modern_visuals(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = Color32::from_rgb(20, 22, 29);
    visuals.panel_fill = Color32::from_rgb(17, 19, 25);
    visuals.extreme_bg_color = Color32::from_rgb(12, 14, 19);
    visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(6);
    visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(6);
    visuals.widgets.active.corner_radius = egui::CornerRadius::same(6);
    visuals.selection.bg_fill = Color32::from_rgb(55, 115, 200);
    ctx.set_visuals(visuals);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppConfig;
    use std::sync::mpsc;
    use std::time::Duration;
    use windows::core::w;
    use windows::Win32::System::Threading::{
        GetCurrentProcess, GetGuiResources, GR_GDIOBJECTS, GR_USEROBJECTS,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateIcon, CreateWindowExW, DestroyWindow, SendMessageTimeoutW, SMTO_NORMAL,
        WINDOW_EX_STYLE, WM_NULL, WS_OVERLAPPED,
    };

    const TIMEOUT: Duration = Duration::from_secs(5);

    fn create_hidden_window() -> HWND {
        unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                None,
                WS_OVERLAPPED,
                0,
                0,
                0,
                0,
                None,
                None,
                None,
                None,
            )
        }
        .unwrap()
    }

    /// eframe과 winit처럼 새 아이콘을 만들어 창에 지정한다
    fn set_new_icon(hwnd: HWND, kind: u32) -> HICON {
        unsafe {
            let icon = CreateIcon(None, 32, 32, 1, 32, [0; 128].as_ptr(), [0; 4096].as_ptr());
            let icon = icon.unwrap();
            SendMessageW(
                hwnd,
                WM_SETICON,
                WPARAM(kind as usize),
                LPARAM(icon.0 as isize),
            );
            icon
        }
    }

    /// 별도 스레드에서 대기를 시작하고, 그 스레드의 표시하지 않는 창 핸들과 대기 결과 수신기를 돌려준다
    fn start_waiting(state: &Arc<SharedState>) -> (HWND, mpsc::Receiver<bool>) {
        let (hwnd_tx, hwnd_rx) = mpsc::channel();
        let (result_tx, result_rx) = mpsc::channel();
        let state = state.clone();
        std::thread::spawn(move || {
            hwnd_tx.send(create_hidden_window().0 as isize).unwrap();
            let _ = result_tx.send(wait_for_settings_request(&state));
        });
        let hwnd = hwnd_rx.recv_timeout(TIMEOUT).unwrap();
        (HWND(hwnd as *mut core::ffi::c_void), result_rx)
    }

    #[test]
    fn exit_request_ends_wait_while_settings_window_is_closed() {
        let state = SharedState::new(AppConfig::default());
        let (_, result) = start_waiting(&state);
        assert!(result.recv_timeout(Duration::from_millis(100)).is_err());
        state.request_exit();
        assert_eq!(result.recv_timeout(TIMEOUT), Ok(false));
    }

    #[test]
    fn show_request_reopens_window_once() {
        let state = SharedState::new(AppConfig::default());
        let (_, result) = start_waiting(&state);
        state.request_show_settings();
        assert_eq!(result.recv_timeout(TIMEOUT), Ok(true));

        // 처리한 요청이 남아 창이 다시 열리면 안 된다
        let (_, result) = start_waiting(&state);
        assert!(result.recv_timeout(Duration::from_millis(100)).is_err());
        state.request_exit();
        assert_eq!(result.recv_timeout(TIMEOUT), Ok(false));
    }

    #[test]
    fn exit_request_wins_over_pending_show_request() {
        let state = SharedState::new(AppConfig::default());
        state.request_show_settings();
        state.request_exit();
        assert!(!wait_for_settings_request(&state));
    }

    #[test]
    fn waiting_thread_still_answers_window_messages() {
        let state = SharedState::new(AppConfig::default());
        let (hwnd, result) = start_waiting(&state);
        let answered = unsafe {
            SendMessageTimeoutW(hwnd, WM_NULL, WPARAM(0), LPARAM(0), SMTO_NORMAL, 3000, None)
        };
        assert_ne!(answered.0, 0);
        state.request_exit();
        assert_eq!(result.recv_timeout(TIMEOUT), Ok(false));
    }

    #[test]
    fn closing_window_releases_icons_set_by_eframe() {
        const REOPENS: u32 = 100;
        let state = SharedState::new(AppConfig::default());
        let mut app = SettingsApp::new(state.clone());
        let count = |kind| unsafe { GetGuiResources(GetCurrentProcess(), kind) };
        let (gdi, user) = (count(GR_GDIOBJECTS), count(GR_USEROBJECTS));
        for _ in 0..REOPENS {
            let hwnd = create_hidden_window();
            set_new_icon(hwnd, ICON_BIG);
            set_new_icon(hwnd, ICON_SMALL);
            state
                .settings_hwnd
                .store(hwnd.0 as isize, Ordering::Release);
            app.on_window_closing();
            unsafe { DestroyWindow(hwnd) }.unwrap();
        }
        let gdi = count(GR_GDIOBJECTS).saturating_sub(gdi);
        let user = count(GR_USEROBJECTS).saturating_sub(user);
        // 함께 실행되는 다른 테스트의 창과 GDI 객체만큼 여유를 둔다
        assert!(
            gdi < REOPENS / 2 && user < REOPENS / 2,
            "{REOPENS} reopens leaked {gdi} GDI and {user} USER objects"
        );
    }

    #[test]
    fn closing_window_keeps_icon_owned_by_winit() {
        let state = SharedState::new(AppConfig::default());
        let mut app = SettingsApp::new(state.clone());
        // 창이 활성화되기 전에는 winit이 지정한 작은 아이콘만 있고, 해제도 winit이 한다
        let hwnd = create_hidden_window();
        let icon = set_new_icon(hwnd, ICON_SMALL);
        state
            .settings_hwnd
            .store(hwnd.0 as isize, Ordering::Release);
        app.on_window_closing();
        unsafe {
            DestroyIcon(icon).unwrap();
            DestroyWindow(hwnd).unwrap();
        }
    }
}
