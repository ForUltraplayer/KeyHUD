pub mod anim;
pub mod chart;
pub mod d2d;
pub mod display;

use crate::overlay::chart::ChartOverlay;
use crate::overlay::d2d::{is_device_lost, D2dShared};
use crate::overlay::display::DisplayOverlay;
use crate::state::SharedState;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
use windows::Win32::Media::{timeBeginPeriod, timeEndPeriod};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, MessageBoxW, MsgWaitForMultipleObjectsEx, PeekMessageW, TranslateMessage,
    MB_ICONWARNING, MB_OK, MB_SETFOREGROUND, MB_TOPMOST, MSG, MWMO_INPUTAVAILABLE, PM_REMOVE,
    QS_ALLINPUT,
};

/// 키 누적 카운트 주기 저장 간격. 저장마다 fsync가 일어나므로 게임 중 디스크 쓰기를 줄이려고 길게 둔다
const COUNT_SAVE_INTERVAL: Duration = Duration::from_secs(30);

/// GPU 장치 분실 뒤 파이프라인 재생성 재시도: 120ms부터 두 배씩 늘려 10초에서 멈추고,
/// 마지막 정상 프레임 이후 연속 실패가 10회를 넘으면 포기한다 (재시도 총 대기 약 45초)
const RECOVER_BASE_DELAY: Duration = Duration::from_millis(120);
const RECOVER_MAX_DELAY: Duration = Duration::from_secs(10);
const RECOVER_MAX_FAILURES: u32 = 10;

pub fn spawn_overlay_thread(state: Arc<SharedState>) -> std::thread::JoinHandle<()> {
    std::thread::Builder::new()
        .name("gpu-overlay".into())
        .spawn(move || run_overlay_loop(state))
        .expect("Failed to spawn overlay thread")
}

/// 필드 선언 순서에 따라 chart -> display -> shared 순으로 안전하게 Drop ([H-6])
struct OverlayPipeline {
    chart: ChartOverlay,
    display: DisplayOverlay,
    shared: D2dShared,
}

impl OverlayPipeline {
    fn new(state: &Arc<SharedState>) -> Option<Self> {
        let shared = D2dShared::new().ok()?;
        let display = DisplayOverlay::new(&shared, state.clone()).ok()?;
        let chart = ChartOverlay::new(&shared, state.clone()).ok()?;
        Some(Self {
            chart,
            display,
            shared,
        })
    }
}

fn run_overlay_loop(state: Arc<SharedState>) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        timeBeginPeriod(1);
    }

    let mut pipeline = match OverlayPipeline::new(&state) {
        Some(p) => Some(p),
        None => {
            eprintln!("Direct2D/DirectComposition overlay init failed");
            unsafe {
                timeEndPeriod(1);
                CoUninitialize();
            }
            return;
        }
    };

    let mut last_cfg_ver = 0u64;
    let mut last_save_check = Instant::now();
    let mut last_count_save = Instant::now();
    // 마지막 정상 프레임 이후 연속 실패(장치 분실·재생성 실패) 횟수와 다음 재생성 시각.
    // pipeline이 None이고 recover_at도 None이면 복구를 포기한 상태
    let mut recover_failures = 0u32;
    let mut recover_at: Option<Instant> = None;
    let mut fps_counter = 0u64;
    let mut fps_window_start = Instant::now();
    let mut prev_active = true;
    let mut force_render = true;

    while state.running.load(Ordering::Acquire) {
        // [H-1] 루프 시작(대기 해제 직후) 시점을 프레임 시작으로 기록해 정확한 FPS 페이싱 보장
        let frame_start = Instant::now();

        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        if !state.running.load(Ordering::Acquire) {
            break;
        }

        let now = Instant::now();
        // [M-3] config와 config_version을 락 안에서 원자적으로 함께 스냅샷
        let (cfg, cur_ver) = state.read_config_with_version();
        let cfg_changed = cur_ver != last_cfg_ver;
        if cfg_changed {
            last_cfg_ver = cur_ver;
        }

        state.tick_recording();

        if now.duration_since(last_save_check) >= Duration::from_millis(400) {
            last_save_check = now;
            let counts_due = now.duration_since(last_count_save) >= COUNT_SAVE_INTERVAL;
            if counts_due {
                last_count_save = now;
            }
            state.save_if_dirty(counts_due);
        }

        if pipeline.is_none() && recover_at.is_some_and(|at| now >= at) {
            pipeline = OverlayPipeline::new(&state);
            if pipeline.is_some() {
                recover_at = None;
                last_cfg_ver = 0;
                force_render = true;
                prev_active = true;
                continue;
            }
            recover_at = next_recover_at(&mut recover_failures, now);
            if recover_at.is_none() {
                notify_overlay_gave_up();
            }
        }

        // 복구 대기 중이거나 포기한 상태: 렌더링 없이 녹화·자동 저장만 계속한다
        let Some(p) = pipeline.as_mut() else {
            state.last_overlay_fps.store(0, Ordering::Relaxed);
            let wait_ms = recover_at.map_or(250, |at| {
                at.saturating_duration_since(Instant::now())
                    .as_millis()
                    .clamp(1, 250) as u32
            });
            wait_for_wake(&state, wait_ms);
            continue;
        };

        let dragging = p.display.is_dragging() || p.chart.is_dragging();
        let need_render = prev_active || cfg_changed || dragging || force_render;
        let mut device_lost = false;
        let mut active = false;

        // [H-5] 완전 유휴 시 GPU 렌더링 및 Present 완전 스킵 (진정한 GPU 0fps 절전!)
        if need_render {
            force_render = false;
            match p
                .display
                .update_and_render(&p.shared, &cfg, &state.keys, cfg_changed, now)
            {
                Ok(a) => {
                    if a {
                        active = true;
                    }
                }
                Err(e) if is_device_lost(&e) => {
                    device_lost = true;
                }
                Err(_) => {}
            }

            if !device_lost {
                let disp_rect = p.display.last_window_rect();
                match p.chart.update_and_render(
                    &p.shared,
                    &cfg,
                    &state.keys,
                    disp_rect,
                    cfg_changed,
                    now,
                ) {
                    Ok(a) => {
                        if a {
                            active = true;
                        }
                    }
                    Err(e) if is_device_lost(&e) => {
                        device_lost = true;
                    }
                    Err(_) => {}
                }
            }

            if device_lost {
                drop(pipeline.take());
                recover_at = next_recover_at(&mut recover_failures, now);
                if recover_at.is_none() {
                    notify_overlay_gave_up();
                }
                continue;
            }

            recover_failures = 0;
            fps_counter += 1;
        }

        let elapsed_fps = now.duration_since(fps_window_start);
        if elapsed_fps >= Duration::from_secs(1) {
            state.last_overlay_fps.store(fps_counter, Ordering::Relaxed);
            fps_counter = 0;
            fps_window_start = now;
        }

        prev_active = active || dragging;

        let target_fps = cfg.fps.clamp(24, 240);
        let frame_dur = Duration::from_micros(1_000_000 / target_fps as u64);

        let wait_ms = if prev_active || cfg_changed {
            let spent = Instant::now().saturating_duration_since(frame_start);
            if spent < frame_dur {
                ((frame_dur - spent).as_millis() as u32).max(1)
            } else {
                0
            }
        } else {
            250
        };

        if wait_ms > 0 && wait_for_wake(&state, wait_ms) {
            force_render = true;
        }
    }

    state.save_now();
    drop(pipeline);

    unsafe {
        timeEndPeriod(1);
        CoUninitialize();
    }
}

/// 메시지 또는 오버레이 깨우기 이벤트를 최대 `wait_ms`만큼 기다린다. 깨우기 이벤트로 깨어났으면 true
fn wait_for_wake(state: &SharedState, wait_ms: u32) -> bool {
    let handles: [HANDLE; 1] = [state.overlay_wake.raw()];
    let wait_res = unsafe {
        MsgWaitForMultipleObjectsEx(Some(&handles), wait_ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE)
    };
    wait_res == WAIT_OBJECT_0
}

/// 연속 실패 횟수를 하나 늘리고 다음 재생성 시각을 돌려준다. 상한을 넘으면 None(포기)
fn next_recover_at(failures: &mut u32, now: Instant) -> Option<Instant> {
    *failures += 1;
    (*failures <= RECOVER_MAX_FAILURES).then(|| now + recover_delay(*failures - 1))
}

fn recover_delay(retry_index: u32) -> Duration {
    RECOVER_BASE_DELAY
        .saturating_mul(1u32 << retry_index.min(16))
        .min(RECOVER_MAX_DELAY)
}

/// 릴리스 빌드는 콘솔이 없으므로 메시지 상자로 알린다. 렌더 루프(녹화·자동 저장)를 막지 않도록 별도 스레드에서 띄움
fn notify_overlay_gave_up() {
    let _ = std::thread::Builder::new()
        .name("overlay-lost-notice".into())
        .spawn(|| unsafe {
            MessageBoxW(
                None,
                w!("GPU 장치를 복구하지 못해 오버레이 표시를 중단했습니다.\n키 카운트 자동 저장과 녹화는 계속 동작합니다.\nKeyHUD를 다시 시작해 주세요."),
                w!("KeyHUD"),
                MB_OK | MB_ICONWARNING | MB_SETFOREGROUND | MB_TOPMOST,
            );
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recover_delay_doubles_then_caps() {
        let ms: Vec<u128> = (0..9).map(|i| recover_delay(i).as_millis()).collect();
        assert_eq!(ms, [120, 240, 480, 960, 1920, 3840, 7680, 10000, 10000]);
        assert_eq!(recover_delay(u32::MAX), RECOVER_MAX_DELAY);
    }

    #[test]
    fn next_recover_at_gives_up_after_max_failures() {
        let now = Instant::now();
        let mut failures = 0;
        let scheduled: Vec<Option<Instant>> = (0..RECOVER_MAX_FAILURES + 1)
            .map(|_| next_recover_at(&mut failures, now))
            .collect();
        assert_eq!(scheduled[0], Some(now + RECOVER_BASE_DELAY));
        assert!(scheduled[..RECOVER_MAX_FAILURES as usize]
            .iter()
            .all(Option::is_some));
        assert_eq!(scheduled[RECOVER_MAX_FAILURES as usize], None);
        let total: Duration = (0..RECOVER_MAX_FAILURES).map(recover_delay).sum();
        assert_eq!(total.as_millis(), 45_240);
    }
}
