pub(crate) mod glow;
use anyhow::{Result, anyhow};
use buadive_agent::AgentHarness;
use buadive_core::{AppConfig, SteeringHub};
use buadive_cursor::typography::{advance, draw_text, inter};
use buadive_voice::VoiceEngine;
use fontdue::Font;
use parking_lot::RwLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use tiny_skia::{FillRule, FilterQuality, Paint, PathBuilder, Pixmap, PixmapPaint, Transform};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
    CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, SelectObject,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT,
    RegisterHotKey, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, UnregisterHotKey, VK_ESCAPE,
    VK_SPACE,
};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    GetMessageW, GetSystemMetrics, HTCLIENT, HWND_TOPMOST, IDC_HAND, IDI_APPLICATION,
    IsWindowVisible, KillTimer, LoadCursorW, LoadIconW, MA_NOACTIVATE, MSG, PostQuitMessage,
    RegisterClassW, SM_CXSCREEN, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_SHOWWINDOW, SetCursor, SetTimer, SetWindowPos, ShowWindow, TranslateMessage, ULW_ALPHA,
    UpdateLayeredWindow, WM_APP, WM_DESTROY, WM_DISPLAYCHANGE, WM_HOTKEY, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_NCHITTEST, WM_RBUTTONUP, WM_SETCURSOR,
    WM_TIMER, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_POPUP,
};
use windows::core::w;

const HOTKEY_BAR_ID: i32 = 0x3D04;
const SHOW_BAR: u32 = WM_APP + 21;
const OPEN_APP: u32 = WM_APP + 22;
static BAR_REGISTERED: AtomicBool = AtomicBool::new(false);
static HIDDEN: AtomicBool = AtomicBool::new(false);

pub fn bar_registered() -> bool {
    BAR_REGISTERED.load(Ordering::Acquire)
}

pub fn open_existing() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW};
    unsafe {
        FindWindowW(
            w!("SunTapBetaDynamicNotchClass"),
            w!("SunTap Beta floating bar"),
        )
        .is_ok_and(|hwnd| PostMessageW(hwnd, OPEN_APP, WPARAM(0), LPARAM(0)).is_ok())
    }
}

pub fn show_bar() {
    let raw = NOTCH_HWND.load(Ordering::Acquire);
    if raw != 0 {
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                HWND(raw as *mut _),
                SHOW_BAR,
                WPARAM(0),
                LPARAM(0),
            );
        }
    }
}

// All visibility changes run on the overlay thread. Never restore a hidden mic.
fn set_hidden(hwnd: HWND, hidden: bool) {
    use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
    HIDDEN.store(hidden, Ordering::Release);
    if hidden {
        finish_typing(hwnd, false);
        let card = {
            let mut slot = state_slot().lock();
            let Some(st) = slot.as_mut() else { return };
            if st.shared.voice.is_listening() {
                st.shared.voice.stop_listening();
            }
            st.last_frame = None;
            st.card = None;
            HWND(st.card_hwnd as *mut _)
        };
        unsafe {
            let _ = ShowWindow(card, SW_HIDE);
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
    } else {
        keep_notch_always_on_top(hwnd, true);
    }
    wake();
}

const HOTKEY_TOGGLE_ID: i32 = 0xBD01;
const TIMER_ANIM_ID: usize = 1;
const TIMER_KEEPALIVE_ID: usize = 2;
const TRAY_ICON_ID: u32 = 0xBD02;
const WM_TRAY_ICON: u32 = WM_APP + 17;
const WM_MOUSELEAVE_MSG: u32 = 0x02A3;

const IDLE_W: i32 = 178;
const IDLE_H: i32 = 42;
const EXP_W: i32 = 610;
const CARD_W: f32 = 340.;

const RELEASE_HOTKEY: u32 = WM_APP + 20;
const REBIND: u32 = WM_APP + 19;
const WAKE: u32 = WM_APP + 18;
static ACTIVE_KEY: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
static NOTCH_HWND: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

pub fn release_shortcut() {
    let raw = NOTCH_HWND.load(Ordering::Acquire);
    if raw != 0 {
        unsafe {
            windows::Win32::UI::WindowsAndMessaging::SendMessageW(
                HWND(raw as *mut _),
                RELEASE_HOTKEY,
                WPARAM(0),
                LPARAM(0),
            );
        }
    }
}

pub fn task_started() {
    // Keep even sub-frame tasks visible for one short pulse.
    if let Some(st) = state_slot().lock().as_mut() {
        if st.shared.config.read().edge_glow {
            st.glow_preview_until = Some(Instant::now() + Duration::from_millis(420));
        }
    }
    wake();
}

pub fn preview_edge_glow() {
    if let Some(st) = state_slot().lock().as_mut() {
        st.glow_preview_until = Some(Instant::now() + Duration::from_secs(4));
    }
    wake();
}

pub fn wake() {
    let raw = NOTCH_HWND.load(Ordering::Acquire);
    if raw != 0 {
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                HWND(raw as *mut _),
                WAKE,
                WPARAM(0),
                LPARAM(0),
            );
        }
    }
}

pub struct NotchShared {
    pub harness: AgentHarness,
    pub voice: VoiceEngine,
    pub hub: SteeringHub,
    pub config: Arc<RwLock<AppConfig>>,
    pub open_companion: Arc<AtomicBool>,
}

struct NotchWindowState {
    shared: Arc<NotchShared>,
    busy: bool,
    anim_progress: f32,
    last_frame: Option<(u32, u32, bool, bool, bool, bool, u32)>,
    card_hwnd: isize,
    editor: isize,
    typing: bool,
    target_window: isize,
    card: Option<(Instant, Pixmap, u8)>,
    last_tool: String,
    tool_since: Option<Instant>,
    hovered_stop: bool,
    tracking_mouse: bool,
    dismissed_output_at: Option<Instant>,
    last_tick: Instant,
    velocity: f32,
    scale: f32,
    last_screen_w: i32,
    wave: [f32; 16],
    timer_running: bool,
    stop_flash_until: Option<Instant>,
    glow_preview_until: Option<Instant>,
}

static NOTCH_STATE: OnceLock<Arc<parking_lot::Mutex<Option<NotchWindowState>>>> = OnceLock::new();

fn state_slot() -> &'static Arc<parking_lot::Mutex<Option<NotchWindowState>>> {
    NOTCH_STATE.get_or_init(|| Arc::new(parking_lot::Mutex::new(None)))
}

fn suntap_logo_pixmap() -> &'static Pixmap {
    static LOGO: OnceLock<Pixmap> = OnceLock::new();
    LOGO.get_or_init(|| {
        let raw = include_bytes!(concat!(env!("OUT_DIR"), "/logo.rgba"));
        let mut pix = Pixmap::new(256, 256).expect("256x256 logo pixmap");
        let dst = pix.data_mut();
        // Convert straight RGBA (from build.rs) -> premultiplied RGBA (required by tiny_skia!)
        for (s, d) in raw.chunks_exact(4).zip(dst.chunks_exact_mut(4)) {
            let a = s[3] as u16;
            d[0] = ((s[0] as u16 * a + 127) / 255) as u8;
            d[1] = ((s[1] as u16 * a + 127) / 255) as u8;
            d[2] = ((s[2] as u16 * a + 127) / 255) as u8;
            d[3] = s[3];
        }
        pix
    })
}

/// Spawns the native Win32 SunTap floating bar overlay on a dedicated UI thread.
/// Uses zero idle CPU/GPU when collapsed and idle.
pub fn spawn_dynamic_notch(shared: Arc<NotchShared>) -> Result<()> {
    *state_slot().lock() = Some(NotchWindowState {
        shared: Arc::clone(&shared),
        busy: false,
        anim_progress: 0.,
        last_frame: None,
        card_hwnd: 0,
        editor: 0,
        typing: false,
        target_window: 0,
        card: None,
        last_tool: String::new(),
        tool_since: None,
        hovered_stop: false,
        tracking_mouse: false,
        dismissed_output_at: None,
        last_tick: Instant::now(),
        velocity: 0.0,
        scale: 1.0,
        last_screen_w: 0,
        wave: [0.0; 16],
        timer_running: false,
        stop_flash_until: None,
        glow_preview_until: None,
    });

    std::thread::Builder::new()
        .name("suntapbeta-dynamic-notch".into())
        .spawn(move || {
            if let Err(e) = run_notch_window(shared) {
                tracing::warn!("Dynamic Notch thread exited: {e:#}");
            }
        })?;
    Ok(())
}

fn run_notch_window(shared: Arc<NotchShared>) -> Result<()> {
    let screen_w = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(800);
    let init_x = (screen_w - IDLE_W) / 2;

    let hwnd = unsafe {
        let hinstance = GetModuleHandleW(None)?;
        let class_name = w!("SunTapBetaDynamicNotchClass");
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(notch_wnd_proc),
            hInstance: hinstance.into(),
            lpszClassName: class_name,
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);

        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class_name,
            w!("SunTap Beta floating bar"),
            WS_POPUP,
            init_x,
            0,
            IDLE_W,
            IDLE_H,
            None,
            None,
            hinstance,
            None,
        )?;
        if hwnd.0.is_null() {
            return Err(anyhow!("CreateWindowExW for Dynamic Notch returned null"));
        }

        let registered = RegisterHotKey(
            hwnd,
            HOTKEY_BAR_ID,
            MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
            VK_SPACE.0 as u32,
        )
        .is_ok();
        BAR_REGISTERED.store(registered, Ordering::Release);
        if !registered {
            tracing::warn!("Ctrl+Alt+Space unavailable for the floating bar");
        }
        let hotkey_str = shared.config.read().hotkeys.toggle_notch.clone();
        if let Ok((mods, vk)) = mic_hotkey(&hotkey_str) {
            if RegisterHotKey(hwnd, HOTKEY_TOGGLE_ID, mods | MOD_NOREPEAT, vk).is_ok() {
                ACTIVE_KEY.store(HOTKEY_TOGGLE_ID, Ordering::Release);
            } else {
                tracing::warn!(
                    "Shortcut {hotkey_str} unavailable. Click the notch or change it in Controls."
                );
            }
        }

        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            init_x,
            0,
            0,
            0,
            SWP_NOSIZE | SWP_NOACTIVATE,
        );
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        add_tray_icon(hwnd);
        hwnd
    };

    use windows::Win32::UI::WindowsAndMessaging::WS_EX_TRANSPARENT;
    let card = unsafe {
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
            w!("STATIC"),
            w!("SunTapBeta Updates"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            GetModuleHandleW(None)?,
            None,
        )?
    };
    use windows::Win32::UI::WindowsAndMessaging::WM_KEYDOWN;
    let (editor, font) = create_editor(hwnd)?;
    NOTCH_HWND.store(hwnd.0 as isize, Ordering::Release);
    if let Some(st) = state_slot().lock().as_mut() {
        let scale = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(hwnd) } as f32 / 96.0;
        st.editor = editor.0 as isize;
        st.card_hwnd = card.0 as isize;
        st.scale = scale
            .clamp(1.0, 2.5)
            .min((screen_w - 32) as f32 / EXP_W as f32);
        st.last_screen_w = screen_w;
    }
    // Always-on low-frequency keepalive (1.5s, ~0% CPU) keeps the notch pinned HWND_TOPMOST
    // and recovers instantly after Win+D, Snipping Tool, UWP overlays, or fullscreen exits!
    unsafe {
        let _ = SetTimer(hwnd, TIMER_KEEPALIVE_ID, 1500, None);
    }
    wake();
    render_and_present(hwnd);

    let mut frame = glow::Frame::default();
    let mut msg = MSG::default();
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if msg.hwnd == hwnd && msg.message == WM_TIMER && msg.wParam.0 == TIMER_ANIM_ID {
                tick_notch_animation(hwnd, &mut frame);
                continue;
            }
            if msg.hwnd == editor && msg.message == WM_KEYDOWN && matches!(msg.wParam.0, 13 | 27) {
                finish_typing(hwnd, msg.wParam.0 == 13);
                continue;
            }
            if msg.hwnd == editor
                && msg.message == windows::Win32::UI::WindowsAndMessaging::WM_SYSKEYDOWN
                && msg.wParam.0 == 0x73
            {
                finish_typing(hwnd, false);
                continue;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = KillTimer(hwnd, TIMER_KEEPALIVE_ID);
        remove_tray_icon(hwnd);
        let _ = UnregisterHotKey(hwnd, ACTIVE_KEY.swap(0, Ordering::AcqRel));
        let _ = DestroyWindow(editor);
        let _ = DeleteObject(font);
        let _ = DestroyWindow(card);
        let _ = DestroyWindow(hwnd);
    }
    Ok(())
}

fn add_tray_icon(hwnd: HWND) {
    unsafe {
        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: TRAY_ICON_ID,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: WM_TRAY_ICON,
            hIcon: LoadIconW(
                GetModuleHandleW(None).unwrap_or_default(),
                windows::core::PCWSTR(1usize as _),
            )
            .or_else(|_| LoadIconW(None, IDI_APPLICATION))
            .unwrap_or_default(),
            ..Default::default()
        };
        let tip = "SunTap Beta · Click to toggle the mic · Right-click for the app";
        for (dst, src) in nid.szTip.iter_mut().zip(tip.encode_utf16()) {
            *dst = src;
        }
        let _ = Shell_NotifyIconW(NIM_ADD, &nid);
    }
}

fn remove_tray_icon(hwnd: HWND) {
    unsafe {
        let nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: TRAY_ICON_ID,
            ..Default::default()
        };
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

unsafe extern "system" fn notch_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        RELEASE_HOTKEY => {
            let old = ACTIVE_KEY.swap(0, Ordering::AcqRel);
            if old != 0 {
                let _ = unsafe { UnregisterHotKey(hwnd, old) };
            }
            let _ = unsafe { UnregisterHotKey(hwnd, HOTKEY_BAR_ID) };
            remove_tray_icon(hwnd);
            LRESULT(0)
        }
        REBIND => {
            let previous = ACTIVE_KEY.load(Ordering::Acquire);
            let new = if previous == HOTKEY_TOGGLE_ID {
                HOTKEY_TOGGLE_ID + 1
            } else {
                HOTKEY_TOGGLE_ID
            };
            let mods = HOT_KEY_MODIFIERS(wparam.0 as u32);
            if unsafe { RegisterHotKey(hwnd, new, mods | MOD_NOREPEAT, lparam.0 as u32) }.is_err() {
                return LRESULT(0);
            }
            ACTIVE_KEY.store(new, Ordering::Release);
            if previous != 0 {
                let _ = unsafe { UnregisterHotKey(hwnd, previous) };
            }
            LRESULT(1)
        }
        SHOW_BAR | OPEN_APP => {
            set_hidden(hwnd, false);
            if msg == OPEN_APP {
                if let Some(st) = state_slot().lock().as_ref() {
                    st.shared.open_companion.store(true, Ordering::SeqCst);
                }
            }
            LRESULT(0)
        }
        WM_HOTKEY => {
            if wparam.0 as i32 == HOTKEY_BAR_ID {
                set_hidden(hwnd, !HIDDEN.load(Ordering::Acquire));
            } else if wparam.0 as i32 == ACTIVE_KEY.load(Ordering::Acquire) {
                toggle_mic(hwnd);
            }
            LRESULT(0)
        }
        WM_TRAY_ICON => {
            let ev = (lparam.0 & 0xFFFF) as u32;
            if ev == WM_LBUTTONUP {
                toggle_mic(hwnd);
            } else if ev == WM_RBUTTONUP {
                if let Some(st) = state_slot().lock().as_ref() {
                    st.shared.open_companion.store(true, Ordering::SeqCst);
                }
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let changed = {
                let mut guard = state_slot().lock();
                if let Some(st) = guard.as_mut() {
                    if !st.tracking_mouse {
                        let mut tme = TRACKMOUSEEVENT {
                            cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                            dwFlags: TME_LEAVE,
                            hwndTrack: hwnd,
                            dwHoverTime: 0,
                        };
                        unsafe {
                            let _ = TrackMouseEvent(&mut tme);
                        }
                        st.tracking_mouse = true;
                    }
                    let prev_stop = st.hovered_stop;
                    st.hovered_stop = over_stop(st, x, y);
                    prev_stop != st.hovered_stop
                } else {
                    false
                }
            };
            if changed {
                render_and_present(hwnd);
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE_MSG => {
            let changed = {
                let mut guard = state_slot().lock();
                if let Some(st) = guard.as_mut() {
                    st.tracking_mouse = false;
                    let had = st.hovered_stop;
                    st.hovered_stop = false;
                    had
                } else {
                    false
                }
            };
            if changed {
                render_and_present(hwnd);
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            handle_notch_click(hwnd, x, y);
            LRESULT(0)
        }
        WM_NCHITTEST => LRESULT(HTCLIENT as isize),
        WM_SETCURSOR => {
            if let Ok(cur) = unsafe { LoadCursorW(None, IDC_HAND) } {
                unsafe { SetCursor(cur) };
                return LRESULT(1);
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WAKE => {
            if let Some(st) = state_slot().lock().as_mut() {
                st.last_tick = Instant::now();
                ensure_timer(hwnd, st, true);
            }
            LRESULT(0)
        }
        WM_DISPLAYCHANGE => {
            keep_notch_always_on_top(hwnd, true);
            LRESULT(0)
        }
        WM_TIMER => {
            if wparam.0 == TIMER_KEEPALIVE_ID {
                keep_notch_always_on_top(hwnd, false);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn keep_notch_always_on_top(hwnd: HWND, force_redraw: bool) {
    if HIDDEN.load(Ordering::Acquire) {
        return;
    }
    let screen_w = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(800);
    let mut needs_redraw = force_redraw;
    if let Some(st) = state_slot().lock().as_mut() {
        let dpi_scale = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(hwnd) } as f32 / 96.0;
        let clamped = dpi_scale
            .clamp(1.0, 2.5)
            .min((screen_w - 32) as f32 / EXP_W as f32);
        if st.last_screen_w != screen_w || (st.scale - clamped).abs() > 0.01 {
            st.last_screen_w = screen_w;
            st.scale = clamped;
            needs_redraw = true;
        }
    }
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            needs_redraw = true;
        }
        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }
    if needs_redraw {
        if let Some(st) = state_slot().lock().as_mut() {
            st.last_frame = None;
        }
        render_and_present(hwnd);
    }
}

fn ensure_timer(hwnd: HWND, st: &mut NotchWindowState, run: bool) {
    if run && !st.timer_running {
        unsafe {
            let _ = SetTimer(hwnd, TIMER_ANIM_ID, 32, None);
        }
        st.timer_running = true;
    } else if !run && st.timer_running {
        unsafe {
            let _ = KillTimer(hwnd, TIMER_ANIM_ID);
        }
        st.timer_running = false;
    }
}

fn create_editor(hwnd: HWND) -> Result<(HWND, windows::Win32::Graphics::Gdi::HFONT)> {
    // The overlay itself never accepts keyboard focus. Clicking the field or
    // keyboard icon shows this native single-line editor (including paste and IME).
    use windows::Win32::UI::WindowsAndMessaging::{
        ES_AUTOHSCROLL, SendMessageW, WINDOW_STYLE, WM_SETFONT,
    };
    let editor = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            w!("EDIT"),
            w!(""),
            WS_POPUP | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
            0,
            0,
            1,
            1,
            hwnd,
            None,
            GetModuleHandleW(None)?,
            None,
        )?
    };
    let font = unsafe {
        let height = (windows::Win32::UI::HiDpi::GetDpiForWindow(hwnd) as i32 * 14) / 96;
        let font = windows::Win32::Graphics::Gdi::CreateFontW(
            -height,
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            1,
            0,
            0,
            5,
            0,
            w!("Segoe UI"),
        );
        SendMessageW(editor, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(0));
        SendMessageW(editor, 0x00c5, WPARAM(4096), LPARAM(0)); // EM_SETLIMITTEXT
        font
    };
    Ok((editor, font))
}
fn has_draft(editor: HWND) -> bool {
    unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowTextLengthW(editor) > 0 }
}
fn take_draft(editor: HWND, submit: bool) -> Option<String> {
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowTextW, SetWindowTextW};
    if !submit {
        return None;
    }
    let mut buf = [0u16; 4097];
    let n = unsafe { GetWindowTextW(editor, &mut buf) } as usize;
    let text = String::from_utf16_lossy(&buf[..n]);
    let text = text.trim();
    unsafe {
        let _ = SetWindowTextW(editor, w!(""));
    }
    (!text.is_empty()).then(|| text.to_owned())
}

#[test]
fn native_edit_retains_draft_on_mode_switch_and_clears_on_submit() -> Result<()> {
    use windows::Win32::UI::WindowsAndMessaging::SetWindowTextW;
    // This editor is never shown, focused or connected to the task runner.
    let (editor, font) = create_editor(HWND::default())?;
    assert_eq!(target_width(false, has_draft(editor)), IDLE_W as f32);
    unsafe {
        SetWindowTextW(editor, w!("  Draft ✨  "))?;
    }
    assert_eq!(target_width(false, has_draft(editor)), EXP_W as f32);
    assert_eq!(take_draft(editor, false), None);
    assert!(has_draft(editor));
    assert_eq!(take_draft(editor, true).as_deref(), Some("Draft ✨"));
    assert_eq!(target_width(false, has_draft(editor)), IDLE_W as f32);
    assert_eq!(take_draft(editor, true), None);
    unsafe {
        DestroyWindow(editor)?;
        let _ = DeleteObject(font);
    }
    Ok(())
}

fn begin_typing(hwnd: HWND) {
    use windows::Win32::UI::{
        Input::KeyboardAndMouse::SetFocus,
        WindowsAndMessaging::{GetForegroundWindow, SetForegroundWindow},
    };
    let mut guard = state_slot().lock();
    let Some(st) = guard.as_mut() else { return };
    if st.shared.voice.is_listening() {
        st.shared.voice.stop_listening();
    }
    let editor = HWND(st.editor as *mut _);
    st.last_frame = None;
    st.typing = true;
    let target = unsafe { GetForegroundWindow() };
    if target != editor {
        st.target_window = target.0 as isize;
    }
    ensure_timer(hwnd, st, true);
    drop(guard);
    render_and_present(hwnd);
    unsafe {
        let _ = SetForegroundWindow(editor);
        let _ = SetFocus(editor);
    }
}

fn finish_typing(hwnd: HWND, submit: bool) {
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, SW_HIDE, SetForegroundWindow,
    };
    let mut guard = state_slot().lock();
    let Some(st) = guard.as_mut() else { return };
    if !st.typing {
        return;
    }
    let editor = HWND(st.editor as *mut _);
    let target = HWND(st.target_window as *mut _);
    let hub = st.shared.hub.clone();
    st.typing = false;
    st.last_frame = None;
    if submit {
        st.anim_progress = 0.;
        st.velocity = 0.;
    }
    ensure_timer(hwnd, st, true);
    drop(guard);
    unsafe {
        if GetForegroundWindow() == editor && !target.0.is_null() {
            let _ = SetForegroundWindow(target);
        }
        let _ = ShowWindow(editor, SW_HIDE);
    }
    if let Some(text) = take_draft(editor, submit) {
        let count = text.split_whitespace().count();
        hub.send(
            buadive_core::SteerEvent::text_final(text, count)
                .in_session(buadive_voice::next_session()),
        );
    }
    render_and_present(hwnd);
}

fn toggle_mic(hwnd: HWND) {
    if HIDDEN.load(Ordering::Acquire) {
        set_hidden(hwnd, false);
    }
    finish_typing(hwnd, false);
    if let Some(st) = state_slot().lock().as_mut() {
        st.shared.voice.toggle_listening();
        st.last_tick = Instant::now();
        ensure_timer(hwnd, st, true);
    }
}

fn bar_width(t: f32) -> f32 {
    IDLE_W as f32 + (EXP_W - IDLE_W) as f32 * t
}

#[derive(Debug, PartialEq)]
enum BarAction {
    Open,
    Mic,
    Type,
    Wave,
    Stop,
}

fn target_width(listening: bool, has_text: bool) -> f32 {
    if listening {
        256.
    } else if has_text {
        EXP_W as f32
    } else {
        IDLE_W as f32
    }
}

fn hit(x: f32, t: f32, listening: bool, busy: bool) -> BarAction {
    if x < 40. {
        return BarAction::Open;
    }
    let right = bar_width(t) - x;
    if right < 40. {
        return if listening {
            BarAction::Type
        } else {
            BarAction::Mic
        };
    }
    if busy && right < 70. {
        return BarAction::Stop;
    }
    if listening {
        BarAction::Wave
    } else {
        BarAction::Type
    }
}

fn over_stop(st: &NotchWindowState, x: i32, _y: i32) -> bool {
    hit(
        x as f32 / st.scale,
        st.anim_progress,
        st.shared.voice.is_listening(),
        st.busy,
    ) == BarAction::Stop
}

fn handle_notch_click(hwnd: HWND, x: i32, _y: i32) {
    let mut guard = state_slot().lock();
    let Some(st) = guard.as_mut() else { return };
    match hit(
        x as f32 / st.scale,
        st.anim_progress,
        st.shared.voice.is_listening(),
        st.busy,
    ) {
        BarAction::Open => {
            st.shared.open_companion.store(true, Ordering::SeqCst);
            drop(guard);
            finish_typing(hwnd, false);
        }
        BarAction::Mic => {
            drop(guard);
            toggle_mic(hwnd);
        }
        BarAction::Type => {
            drop(guard);
            begin_typing(hwnd);
        }
        BarAction::Wave => {}
        BarAction::Stop => {
            let live = st.shared.harness.status();
            st.shared.hub.request_cancel();
            st.shared.voice.stop_listening();
            st.dismissed_output_at = live.output_updated_at;
            st.stop_flash_until = Some(Instant::now() + Duration::from_millis(300));
            ensure_timer(hwnd, st, true);
            drop(guard);
            finish_typing(hwnd, false);
        }
    }
}

#[test]
fn bar_controls_remain_reachable_in_both_modes() {
    for t in [0., 0.2, 0.7, 1.] {
        let w = bar_width(t);
        for busy in [true, false] {
            assert_eq!(hit(22., t, true, busy), BarAction::Open);
            assert_eq!(hit(60., t, false, busy), BarAction::Type);
            assert_eq!(hit(60., t, true, busy), BarAction::Wave);
            assert_eq!(hit(w - 20., t, true, busy), BarAction::Type);
            assert_eq!(hit(w - 20., t, false, busy), BarAction::Mic);
        }
        assert_eq!(hit(w - 54., t, false, true), BarAction::Stop);
    }
}
#[test]
fn empty_edit_and_submitted_task_are_compact() {
    assert_eq!(target_width(false, false), IDLE_W as f32);
    assert_eq!(target_width(false, true), EXP_W as f32);
    assert_eq!(target_width(true, true), target_width(true, false));
}

fn update_card(st: &mut NotchWindowState, live: &buadive_agent::LiveStatus) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{SM_CYSCREEN, SW_HIDE};
    let hwnd = HWND(st.card_hwnd as *mut _);
    if hwnd.0.is_null() {
        return false;
    }
    if live.tool_text != st.last_tool {
        st.last_tool.clone_from(&live.tool_text);
        st.tool_since = (!st.last_tool.is_empty()).then(Instant::now);
    }
    let reply = live
        .output_updated_at
        .filter(|t| Some(*t) != st.dismissed_output_at && !live.output_text.trim().is_empty());
    let notice = match (reply, st.tool_since) {
        (_, Some(t))
            if live.running && !st.shared.hub.is_cancelled() && reply.is_none_or(|r| r < t) =>
        {
            Some((t, 3.2, "TOOL", live.tool_text.as_str()))
        }
        (Some(t), _) => Some((t, 8.0, "REPLY", live.output_text.as_str())),
        _ => None,
    };
    let Some((at, secs, label, body)) =
        notice.filter(|(t, d, _, _)| t.elapsed().as_secs_f32() < *d)
    else {
        if st.card.take().is_some() {
            unsafe {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
        }
        return false;
    };
    let age = at.elapsed().as_secs_f32();
    let alpha = ((age / 0.15).min((secs - age) / 0.3).clamp(0., 1.) * 255.) as u8;
    if st.card.as_ref().is_none_or(|(id, _, _)| *id != at) {
        st.card = paint_card(st.scale, label, body).map(|img| (at, img, 0));
    }
    if let Some((_, img, previous)) = &mut st.card {
        if *previous != alpha {
            let x = unsafe { GetSystemMetrics(SM_CXSCREEN) }
                - img.width() as i32
                - (20. * st.scale) as i32;
            let y = unsafe { GetSystemMetrics(SM_CYSCREEN) }
                - img.height() as i32
                - (74. * st.scale) as i32;
            present_layered(hwnd, x, y, img, alpha);
            *previous = alpha;
        }
    }
    true
}

fn glow_strength(enabled: bool, preview: bool, running: bool) -> f32 {
    if enabled && (preview || running) {
        1.
    } else {
        0.
    }
}

#[test]
fn glow_needs_work_or_explicit_preview() {
    assert_eq!(glow_strength(true, false, false), 0.);
    assert_eq!(glow_strength(true, false, true), 1.);
    assert_eq!(glow_strength(true, true, false), 1.);
    assert_eq!(glow_strength(false, true, true), 0.);
}

fn tick_notch_animation(hwnd: HWND, frame: &mut glow::Frame) {
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    // Query the native editor without holding the state lock across Win32 messages.
    let focused = state_slot()
        .lock()
        .as_ref()
        .filter(|st| st.typing)
        .map(|st| HWND(st.editor as *mut _));
    if focused.is_some_and(|editor| unsafe { GetForegroundWindow() != editor }) {
        finish_typing(hwnd, false);
        return;
    }
    let has_text = focused.is_some_and(has_draft);
    let (keep_animating, scale, strength, energy) = {
        let mut guard = state_slot().lock();
        let Some(st) = guard.as_mut() else { return };
        let dt = st.last_tick.elapsed().as_secs_f32().min(0.05);
        st.last_tick = Instant::now();
        let levels = if st.shared.voice.is_listening() {
            st.shared.voice.ui_state().waveform
        } else {
            [0.; 16]
        };
        let shared = Arc::clone(&st.shared);
        let live = shared.harness.live_status.read();
        if st.typing && st.shared.voice.is_listening() {
            drop(guard);
            finish_typing(hwnd, false);
            return;
        }
        if !st.typing
            && (live.running || buadive_voice::duplex::speaking())
            && !buadive_cursor::is_synthetic_escape_active()
            && unsafe { GetAsyncKeyState(VK_ESCAPE.0 as i32) } < 0
        {
            st.shared.hub.request_cancel();
        }
        let listening = st.shared.voice.is_listening();
        let visible = !HIDDEN.load(Ordering::Acquire) && update_card(st, &live);
        let speaking = buadive_voice::duplex::speaking();
        st.busy =
            live.running || speaking || st.stop_flash_until.is_some_and(|at| at > Instant::now());
        let target = (target_width(listening, has_text) - IDLE_W as f32) / (EXP_W - IDLE_W) as f32;

        // Critically damped spring for width/base expansion
        let diff = st.anim_progress - target;
        let rate = 24.0;
        let decay = (-rate * dt).exp();
        let v = st.velocity + rate * diff;
        st.anim_progress = target + (diff + v * dt) * decay;
        st.velocity = (st.velocity - rate * v * dt) * decay;

        for (bar, level) in st.wave.iter_mut().zip(levels) {
            *bar += (level - *bar) * (1.0 - (-22.0 * dt).exp());
        }

        let base_settled = (target - st.anim_progress).abs() < 0.001 && st.velocity.abs() < 0.04;
        if base_settled {
            st.anim_progress = target;
            st.velocity = 0.;
        }
        let preview = st
            .glow_preview_until
            .is_some_and(|end| end > Instant::now());
        let energy = st.wave.iter().copied().fold(0_f32, f32::max).clamp(0., 1.);
        let strength = glow_strength(shared.config.read().edge_glow, preview, live.running);
        (
            !base_settled || visible || st.typing || listening || st.busy,
            st.scale,
            strength,
            energy,
        )
    };
    // Never hold the live task or input locks during window drawing.
    let glowing = frame.update(hwnd, scale, strength, energy);
    if let Some(st) = state_slot().lock().as_mut() {
        ensure_timer(hwnd, st, keep_animating || glowing);
    }
    render_and_present(hwnd);
}

fn render_and_present(hwnd: HWND) {
    if HIDDEN.load(Ordering::Acquire) {
        return;
    }
    let mut guard = state_slot().lock();
    let Some(st) = guard.as_mut() else { return };
    let listening = st.shared.voice.is_listening();
    let editing = st.typing && !listening;
    let key = (
        st.anim_progress.to_bits(),
        st.scale.to_bits(),
        listening,
        editing,
        st.busy,
        st.hovered_stop,
        if listening {
            static ORIGIN: OnceLock<Instant> = OnceLock::new();
            (ORIGIN.get_or_init(Instant::now).elapsed().as_millis() / 32) as u32
        } else {
            0
        },
    );
    if st.last_frame.as_ref() == Some(&key) {
        return;
    }
    st.last_frame = Some(key);
    let scale = st.scale;
    let editor = HWND(st.editor as *mut _);
    let inset = if st.busy { 120. } else { 90. };
    let Some(img) = paint_bar(
        st.anim_progress,
        scale,
        &st.wave,
        st.busy,
        listening,
        editing,
        st.hovered_stop,
        key.6 as f32 * 0.032,
    ) else {
        return;
    };
    drop(guard);
    let x = (unsafe { GetSystemMetrics(SM_CXSCREEN) } - img.width() as i32) / 2;
    let y = (7. * scale).round() as i32;
    present_layered(hwnd, x, y, &img, 255);
    if editing {
        // The owned EDIT stays above its layered owner, including on keep-alive.
        unsafe {
            let _ = SetWindowPos(
                editor,
                HWND_TOPMOST,
                x + (46. * scale).round() as i32,
                y + (10. * scale).round() as i32,
                img.width() as i32 - (inset * scale).ceil() as i32,
                (19. * scale).round() as i32,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    }
}

fn fill(img: &mut Pixmap, s: f32, rect: [f32; 5], rgba: [u8; 4]) {
    let [x, y, w, h, r] = rect;
    let mut paint = Paint::default();
    let [red, green, b, a] = rgba;
    paint.set_color_rgba8(red, green, b, a);
    if let Some(p) = rounded_rect(x, y, w, h, r) {
        img.fill_path(
            &p,
            &paint,
            FillRule::Winding,
            Transform::from_scale(s, s),
            None,
        );
    }
}

fn shell(w: f32, h: f32, r: f32, s: f32) -> Option<Pixmap> {
    let mut img = Pixmap::new((w * s).ceil() as u32, (h * s).ceil() as u32)?;
    fill(&mut img, s, [1., 3., w - 2., h - 3., r], [64, 35, 7, 42]);
    fill(
        &mut img,
        s,
        [1., 0., w - 2., h - 3., r],
        [228, 194, 134, 255],
    );
    fill(
        &mut img,
        s,
        [2., 1., w - 4., h - 5., r - 1.],
        [255, 252, 244, 255],
    );
    Some(img)
}

fn paint_card(s: f32, label: &str, body: &str) -> Option<Pixmap> {
    let font = inter(false)?;
    let lines = wrap_text_lines(
        &body.chars().take(520).collect::<String>(),
        Some(font),
        14. * s,
        (CARD_W - 44.) * s,
        5,
    );
    let h = 56. + lines.len() as f32 * 19.;
    let mut img = shell(CARD_W, h, 18., s)?;
    fill(&mut img, s, [18., 16., 8., 8., 4.], [255, 151, 17, 255]);
    draw_text(
        &mut img,
        inter(true)?,
        label,
        11. * s,
        (33. * s) as i32,
        (24. * s) as i32,
        (148, 76, 9),
    );
    for (i, line) in lines.iter().enumerate() {
        let t = truncate_head(line, font, 14. * s, (CARD_W - 38.) * s);
        draw_text(
            &mut img,
            font,
            &t,
            14. * s,
            (18. * s) as i32,
            ((46. + 19. * i as f32) * s) as i32,
            (45, 35, 24),
        );
    }
    Some(img)
}

/// A fan of warm filaments. Their shared envelope follows pitch from left to
/// right. The slow carrier keeps a quiet open mic visually distinct from mute.
fn paint_wave(img: &mut Pixmap, scale: f32, width: f32, bands: &[f32; 16], time: f32) {
    use std::f32::consts::{PI, TAU};
    use tiny_skia::{Color, GradientStop, LinearGradient, Point, SpreadMode, Stroke};
    let length = (width - 10.).max(10.);
    let energy = bands.iter().copied().fold(0f32, f32::max).min(1.);
    let transform = Transform::from_scale(scale, scale);
    let mut pen = Paint::default();
    if let Some(shader) = LinearGradient::new(
        Point::from_xy(44., 0.),
        Point::from_xy(44. + length, 0.),
        vec![
            GradientStop::new(0., Color::from_rgba8(249, 164, 23, 245)),
            GradientStop::new(0.33, Color::from_rgba8(247, 87, 24, 255)),
            GradientStop::new(0.58, Color::from_rgba8(230, 56, 70, 250)),
            GradientStop::new(0.82, Color::from_rgba8(252, 117, 13, 255)),
            GradientStop::new(1., Color::from_rgba8(255, 183, 39, 240)),
        ],
        SpreadMode::Pad,
        Transform::identity(),
    ) {
        pen.shader = shader;
    }
    let count = length.ceil() as usize;
    let mut paths: [PathBuilder; 9] = std::array::from_fn(|_| PathBuilder::new());
    for i in 0..=count {
        let u = i as f32 / count as f32;
        let j = u * 15.;
        let mix = j.fract().powi(2) * (3. - 2. * j.fract());
        let local = bands[j.floor() as usize] * (1. - mix) + bands[j.ceil() as usize] * mix;
        let radius = (PI * u).sin().max(0.).sqrt()
            * (3.3 + 0.9 * (2. * time).sin() + 3.4 * energy + 6. * local);
        let phase = TAU * 2.15 * u - 2.9 * time + 0.5 * (time + TAU * u).sin();
        for (n, path) in paths.iter_mut().enumerate() {
            let offset = (n as f32 - 4.) * 0.25;
            let y = 19.5
                + radius
                    * (0.72 * (phase + offset * 1.55).sin()
                        + 0.28 * (TAU * 3.5 * u + time * 3.2 + offset).sin());
            if i == 0 {
                path.move_to(44., y);
            } else {
                path.line_to(44. + u * length, y);
            }
        }
    }
    for (i, path) in paths.into_iter().enumerate() {
        if let Some(path) = path.finish() {
            let width = if i == 0 || i == 8 {
                1.35
            } else if i == 4 {
                1.0
            } else {
                0.42
            };
            img.stroke_path(
                &path,
                &pen,
                &Stroke {
                    width,
                    ..Default::default()
                },
                transform,
                None,
            );
        }
    }
}

#[test]
fn waveform_moves_at_rest_and_responds_to_pitch() {
    let render = |bands, t| paint_bar(0.2, 1., &bands, false, true, false, false, t).unwrap();
    assert_ne!(render([0.; 16], 0.).data(), render([0.; 16], 0.5).data());
    let mut bass = [0.; 16];
    bass[2] = 1.;
    let mut treble = [0.; 16];
    treble[13] = 1.;
    assert_ne!(render(bass, 1.).data(), render(treble, 1.).data());
}

#[allow(clippy::too_many_arguments)]
fn paint_bar(
    t: f32,
    s: f32,
    wave: &[f32; 16],
    busy: bool,
    listening: bool,
    typing: bool,
    hover: bool,
    time: f32,
) -> Option<Pixmap> {
    let w = bar_width(t);
    let mut img = shell(w, IDLE_H as f32, 20., s)?;
    let k = 25. * s / 256.;
    img.draw_pixmap(
        0,
        0,
        suntap_logo_pixmap().as_ref(),
        &PixmapPaint {
            quality: FilterQuality::Bicubic,
            ..Default::default()
        },
        Transform::from_row(k, 0., 0., k, 12. * s, 7. * s),
        None,
    );
    let field_w = w - if busy { 110. } else { 80. };
    let ink = [83, 46, 17, 255];
    let gold = [255, 191, 63, 255];
    let x = w - 22.;
    if listening {
        paint_wave(&mut img, s, field_w, wave, time);
    } else {
        fill(
            &mut img,
            s,
            [39., 6., field_w, 27., 8.],
            if typing { gold } else { [230, 216, 193, 255] },
        );
        fill(&mut img, s, [40., 7., field_w - 2., 25., 7.], [255; 4]);
        if !typing {
            draw_text(
                &mut img,
                inter(false)?,
                "Type…",
                12. * s,
                (47. * s) as i32,
                (24. * s) as i32,
                (135, 117, 97),
            );
        }
    }
    if busy {
        fill(
            &mut img,
            s,
            [w - 65., 8., 23., 23., 11.5],
            if hover { [192, 64, 28, 255] } else { ink },
        );
        fill(&mut img, s, [w - 57.5, 15.5, 8., 8., 2.], [255; 4]);
    }
    fill(&mut img, s, [x - 14., 5.5, 28., 28., 14.], gold);
    if listening {
        fill(&mut img, s, [x - 9., 13., 18., 13., 3.], ink);
        fill(&mut img, s, [x - 7.5, 14.5, 15., 10., 1.5], gold);
        for y in [16., 18.7] {
            for i in 0..4 {
                fill(
                    &mut img,
                    s,
                    [x - 5.9 + i as f32 * 3.4, y, 1.8, 1.6, 0.4],
                    ink,
                );
            }
        }
        fill(&mut img, s, [x - 4., 21.5, 8., 1.6, 0.6], ink);
    } else {
        fill(&mut img, s, [x - 3., 11., 6., 10.8, 3.], ink);
        let mut arc = PathBuilder::new();
        arc.move_to(x - 5.6, 18.);
        arc.cubic_to(x - 5.6, 26., x + 5.6, 26., x + 5.6, 18.);
        let mut pen = Paint::default();
        pen.set_color_rgba8(83, 46, 17, 255);
        img.stroke_path(
            &arc.finish()?,
            &pen,
            &tiny_skia::Stroke {
                width: 1.7,
                line_cap: tiny_skia::LineCap::Round,
                ..Default::default()
            },
            Transform::from_scale(s, s),
            None,
        );
        fill(&mut img, s, [x - 1., 23., 2., 4.8, 1.], ink);
    }
    Some(img)
}

fn truncate_head(text: &str, f: &Font, size: f32, max_w: f32) -> String {
    let ellipsis_w = advance(f.metrics('…', size).advance_width, size);
    let mut width = 0.0;
    let mut cut = None;
    for (idx, ch) in text.char_indices() {
        let cw = advance(f.metrics(ch, size).advance_width, size);
        if width + cw + ellipsis_w > max_w {
            cut = Some(idx);
            break;
        }
        width += cw;
    }
    match cut {
        None => text.to_string(),
        Some(idx) => format!("{}…", text[..idx].trim_end()),
    }
}

fn wrap_text_lines(
    text: &str,
    font: Option<&Font>,
    size: f32,
    max_w: f32,
    max_lines: usize,
) -> Vec<String> {
    let measure = |s: &str| -> f32 {
        match font {
            Some(f) => s
                .chars()
                .map(|c| advance(f.metrics(c, size).advance_width, size))
                .sum(),
            None => s.chars().count() as f32 * (size * 0.55),
        }
    };
    let mut out: Vec<String> = Vec::new();
    for para in text.lines() {
        let words: Vec<&str> = para.split_whitespace().collect();
        if words.is_empty() {
            continue;
        }
        let mut line = String::new();
        for word in words {
            let candidate = if line.is_empty() {
                word.to_string()
            } else {
                format!("{} {}", line, word)
            };
            if measure(&candidate) <= max_w || line.is_empty() {
                line = candidate;
            } else {
                out.push(line);
                if out.len() >= max_lines {
                    if let Some(last) = out.last_mut() {
                        if !last.ends_with('…') {
                            last.push('…');
                        }
                    }
                    return out;
                }
                line = word.to_string();
            }
        }
        if !line.is_empty() {
            out.push(line);
            if out.len() >= max_lines {
                return out;
            }
        }
    }
    out
}

fn rounded_rect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
    let r = r.min(w * 0.5).min(h * 0.5);
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.quad_to(x + w, y, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.quad_to(x + w, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.quad_to(x, y + h, x, y + h - r);
    pb.line_to(x, y + r);
    pb.quad_to(x, y, x + r, y);
    pb.close();
    pb.finish()
}

fn present_layered(hwnd: HWND, screen_x: i32, screen_y: i32, pixmap: &Pixmap, alpha: u8) {
    present_behind(hwnd, HWND_TOPMOST, screen_x, screen_y, pixmap, alpha);
}

fn present_behind(
    hwnd: HWND,
    after: HWND,
    screen_x: i32,
    screen_y: i32,
    pixmap: &Pixmap,
    alpha: u8,
) {
    let w = pixmap.width() as i32;
    let h = pixmap.height() as i32;
    unsafe {
        let mem_dc = CreateCompatibleDC(None);
        if mem_dc.is_invalid() {
            return;
        }
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits_ptr: *mut core::ffi::c_void = std::ptr::null_mut();
        let Ok(hbmp) = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits_ptr, None, 0)
        else {
            let _ = DeleteDC(mem_dc);
            return;
        };
        let src = pixmap.data();
        let dst = std::slice::from_raw_parts_mut(bits_ptr as *mut u8, (w * h * 4) as usize);
        for (s, d) in src.chunks_exact(4).zip(dst.chunks_exact_mut(4)) {
            d[0] = s[2];
            d[1] = s[1];
            d[2] = s[0];
            d[3] = s[3];
        }
        let old = SelectObject(mem_dc, hbmp);
        let dst_pt = POINT {
            x: screen_x,
            y: screen_y,
        };
        let size = SIZE { cx: w, cy: h };
        let src_pt = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: alpha,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let _ = UpdateLayeredWindow(
            hwnd,
            None,
            Some(&dst_pt),
            Some(&size),
            mem_dc,
            Some(&src_pt),
            COLORREF(0),
            Some(&blend),
            ULW_ALPHA,
        );
        let _ = SetWindowPos(
            hwnd,
            after,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        let _ = SelectObject(mem_dc, old);
        let _ = DeleteObject(hbmp);
        let _ = DeleteDC(mem_dc);
    }
}

fn parse_hotkey(spec: &str) -> Result<(HOT_KEY_MODIFIERS, u32)> {
    let mut mods = HOT_KEY_MODIFIERS(0);
    let mut key = None;
    for part in spec.split('+').map(|s| s.trim().to_ascii_uppercase()) {
        let modifier = match part.as_str() {
            "ALT" => MOD_ALT,
            "CTRL" | "CONTROL" => MOD_CONTROL,
            "SHIFT" => MOD_SHIFT,
            s => {
                anyhow::ensure!(key.is_none(), "Use only one key with the modifiers");
                key = Some(match s {
                    "SPACE" => VK_SPACE.0 as u32,
                    s if s.len() == 1 && s.as_bytes()[0].is_ascii_alphanumeric() => {
                        s.as_bytes()[0] as u32
                    }
                    s if s.starts_with('F') => {
                        let f = s[1..].parse::<u32>().unwrap_or_default();
                        anyhow::ensure!(
                            (1..=24).contains(&f) && f != 12,
                            "Choose F1–F11 or F13–F24"
                        );
                        0x70 + f - 1
                    }
                    _ => {
                        return Err(anyhow!(
                            "Use Ctrl, Shift or Alt with Space, a letter, number or function key"
                        ));
                    }
                });
                continue;
            }
        };
        anyhow::ensure!(mods.0 & modifier.0 == 0, "Remove the duplicate modifier");
        mods |= modifier;
    }
    anyhow::ensure!(mods.0 != 0, "Include Ctrl, Alt or Shift");
    Ok((mods, key.ok_or_else(|| anyhow!("Add a key such as Space"))?))
}

pub fn registered() -> bool {
    ACTIVE_KEY.load(Ordering::Acquire) != 0
}

fn mic_hotkey(spec: &str) -> Result<(HOT_KEY_MODIFIERS, u32)> {
    let chord = parse_hotkey(spec)?;
    anyhow::ensure!(
        chord != (MOD_CONTROL | MOD_ALT, VK_SPACE.0 as u32),
        "Ctrl+Alt+Space is reserved for the floating bar"
    );
    Ok(chord)
}

#[test]
fn visibility_is_separate_from_voice() {
    assert!(mic_hotkey("Alt + Control + Space").is_err());
    assert!(mic_hotkey("Ctrl+Alt+Shift+Space").is_ok());
}

pub fn rebind(previous: &str, requested: &str) -> Result<()> {
    let (mods, key) = mic_hotkey(requested)?;
    if registered() && parse_hotkey(previous).ok() == Some((mods, key)) {
        return Ok(());
    }
    let raw = NOTCH_HWND.load(Ordering::Acquire);
    anyhow::ensure!(raw != 0, "The notch is still starting");
    let result = unsafe {
        windows::Win32::UI::WindowsAndMessaging::SendMessageW(
            HWND(raw as *mut _),
            REBIND,
            WPARAM(mods.0 as usize),
            LPARAM(key as isize),
        )
    };
    anyhow::ensure!(
        result.0 == 1,
        "Shortcut unavailable. Try a different combination."
    );
    Ok(())
}

#[test]
fn validate_shortcuts_without_silent_fallbacks() {
    assert_eq!(
        parse_hotkey(" Ctrl + alt + k ").unwrap(),
        (MOD_ALT | MOD_CONTROL, 75)
    );
    assert_eq!(parse_hotkey("Shift+F9").unwrap().1, 0x78);
    for invalid in [
        "",
        "Alt",
        "A",
        "Alt+Shift+X+Y",
        "Ctrl+Ctrl+K",
        "Ctrl+F12",
        "Alt+Unknown",
    ] {
        assert!(parse_hotkey(invalid).is_err());
    }
}

pub fn preview(path: &str) -> Result<()> {
    let mut img = Pixmap::new(960, 580).unwrap();
    img.fill(tiny_skia::Color::from_rgba8(240, 235, 225, 255));
    let levels = [
        0.1, 0.2, 0.45, 0.32, 0.9, 0.62, 0.25, 0.15, 0.72, 0.9, 0.52, 0.2, 0.16, 0.36, 0.21, 0.1,
    ];
    let mut edit = paint_bar(1., 1.5, &levels, false, false, true, false, 0.).unwrap();
    draw_text(
        &mut edit,
        inter(false).unwrap(),
        "Open Calculator",
        21.,
        69,
        37,
        (48, 38, 25),
    );
    fill(&mut edit, 1.5, [142., 11., 1., 17., 0.5], [87, 57, 29, 255]);
    for (x, y, p) in [
        (
            346,
            38,
            paint_bar(0., 1.5, &levels, false, false, false, false, 0.),
        ),
        (22, 124, Some(edit)),
        (
            288,
            210,
            paint_bar(
                (256. - IDLE_W as f32) / (EXP_W - IDLE_W) as f32,
                1.5,
                &levels,
                false,
                true,
                false,
                false,
                1.6,
            ),
        ),
        (405, 302, paint_card(1.5, "TOOL", "Opening Calculator…")),
        (405, 434, paint_card(1.5, "REPLY", "Calculator is open.")),
    ] {
        let p = p.ok_or_else(|| anyhow!("Could not draw bar"))?;
        img.draw_pixmap(
            x,
            y,
            p.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    }
    img.save_png(path)?;
    Ok(())
}
