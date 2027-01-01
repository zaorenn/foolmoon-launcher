//! MoonCall as pieces of glass that stand on the desktop beside each other, with no window round them: Windows itself blurs what is behind
//! each of them, and between them the desktop is seen as it is. The page says where they are and draws its colours over them. Unlike
//! the liquid glass (liquid.rs) nothing of the screen is captured for it, so a call costs no more than in a whole window.
#![allow(unsafe_op_in_unsafe_fn)]

use windows62::Win32::Foundation::*;
use windows62::Win32::Graphics::{Dwm::*, Gdi::*};
use windows62::Foundation::{IPropertyValue, PropertyValue};
use windows62::Graphics::Effects::*;
use windows62::Win32::System::WinRT::{Composition::ICompositorDesktopInterop, Graphics::Direct2D::*, *};
use windows62::System::DispatcherQueueController;
use windows62::UI::Composition::{CompositionBrush, CompositionEffectSourceParameter, Compositor, ContainerVisual, Desktop::DesktopWindowTarget, RectangleClip, SpriteVisual};
use windows62::Win32::UI::{Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass}, WindowsAndMessaging::*};
use windows62::core::*;
use windows62::UI::ViewManagement::UISettings;
use windows_numerics::{Vector2, Vector3};

/// One of Direct2D's own effects, as the compositor wants it told: which, its number, and what goes in.
#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
struct Effect(GUID, IPropertyValue, IGraphicsEffectSource);
impl IGraphicsEffectSource_Impl for Effect_Impl {}
impl IGraphicsEffect_Impl for Effect_Impl {
    fn Name(&self) -> Result<HSTRING> {
        Ok(HSTRING::new())
    }
    fn SetName(&self, _: &HSTRING) -> Result<()> {
        Ok(())
    }
}
impl IGraphicsEffectD2D1Interop_Impl for Effect_Impl {
    fn GetEffectId(&self) -> Result<GUID> {
        Ok(self.0)
    }
    fn GetNamedPropertyMapping(&self, _: &PCWSTR, _: *mut u32, _: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn GetPropertyCount(&self) -> Result<u32> {
        Ok(1)
    }
    fn GetProperty(&self, _: u32) -> Result<IPropertyValue> {
        Ok(self.1.clone())
    }
    fn GetSource(&self, _: u32) -> Result<IGraphicsEffectSource> {
        Ok(self.2.clone())
    }
    fn GetSourceCount(&self) -> Result<u32> {
        Ok(1)
    }
}
const SATURATION: GUID = GUID::from_u128(0x5cb2d9cf_327d_459f_a0ce_40c0b2086bf7);
/// What is behind the window, out of focus and its colours made stronger, as light comes through frosted glass.
fn frost(c: &Compositor) -> Result<CompositionBrush> {
    let from = CompositionEffectSourceParameter::Create(h!("behind"))?.cast()?;
    // (Windows gives it blurred already)
    let all: IGraphicsEffect = Effect(SATURATION, PropertyValue::CreateSingle(1.7)?.cast()?, from).into();
    let brush = c.CreateEffectFactory(&all)?.CreateBrush()?;
    brush.SetSourceParameter(h!("behind"), &c.CreateHostBackdropBrush()?)?;
    brush.cast()
}

struct Panes {
    c: Compositor,
    /// What is behind the window, blurred by Windows.
    back: CompositionBrush,
    all: ContainerVisual,
    list: Vec<(SpriteVisual, RectangleClip)>,
    _on: DesktopWindowTarget,
    _queue: Option<DispatcherQueueController>,
    under: HWND,
}
impl Drop for Panes {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.under) };
    }
}
impl Panes {
    fn new(h: HWND) -> Result<Panes> {
        unsafe {
            let yes = BOOL(1);
            DwmSetWindowAttribute(h, DWMWA_USE_HOSTBACKDROPBRUSH, &yes as *const _ as _, 4)?;
            // (one per thread, and only where there is none yet)
            let queue = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_NONE }).ok();
            let c = Compositor::new()?;
            // (a window of its own under the interface: what is drawn into the window itself is hidden by the interface even where that is clear)
            unsafe extern "system" fn plain(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
                unsafe { if m == WM_ERASEBKGND { LRESULT(1) } else { DefWindowProcW(h, m, w, l) } }
            }
            let class = w!("MoonCallGlass");
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(plain), lpszClassName: class, ..Default::default() });
            let under = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TRANSPARENT, class, w!(""), WS_CHILD | WS_VISIBLE | WS_DISABLED, 0, 0, 16_000, 10_000, Some(h), None, None, None)?;
            SetWindowPos(under, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE)?;
            let on = c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(under, true)?;
            let all = c.CreateContainerVisual()?;
            on.SetRoot(&all)?;
            let back = frost(&c)?;
            Ok(Panes { c, back, all, list: vec![], _on: on, _queue: queue, under })
        }
    }
    /// Each pane: left, top, width, height and how round, in pixels of the screen.
    fn set(&mut self, panes: &[[i32; 5]]) -> Result<()> {
        while self.list.len() > panes.len() {
            if let Some((v, _)) = self.list.pop() {
                self.all.Children()?.Remove(&v)?;
            }
        }
        while self.list.len() < panes.len() {
            let (v, clip) = (self.c.CreateSpriteVisual()?, self.c.CreateRectangleClip()?);
            v.SetBrush(&self.back)?;
            v.SetClip(&clip)?;
            self.all.Children()?.InsertAtTop(&v)?;
            self.list.push((v, clip));
        }
        for ((v, clip), p) in self.list.iter().zip(panes) {
            let [x, y, w, h, r] = p.map(|n| n as f32);
            v.SetOffset(Vector3 { X: x, Y: y, Z: 0. })?;
            v.SetSize(Vector2 { X: w, Y: h })?;
            clip.SetRight(w)?;
            clip.SetBottom(h)?;
            let r = Vector2 { X: r, Y: r };
            clip.SetTopLeftRadius(r)?;
            clip.SetTopRightRadius(r)?;
            clip.SetBottomLeftRadius(r)?;
            clip.SetBottomRightRadius(r)?;
        }
        Ok(())
    }
}

/// Whether Windows blurs what is behind a window here: from Windows 11 on, and not while its transparency is off or the battery is being spared.
fn can(h: HWND) -> bool {
    let yes = BOOL(1);
    unsafe { DwmSetWindowAttribute(h, DWMWA_USE_HOSTBACKDROPBRUSH, &yes as *const _ as _, 4) }.is_ok() && UISettings::new().and_then(|s| s.AdvancedEffectsEnabled()).unwrap_or(true) && !foolmoon_core::system::battery_saver()
}

/// Black in the window's own bitmap is where nothing is.
fn clear_frame(h: HWND) {
    unsafe {
        let mut r = RECT::default();
        let _ = GetWindowRect(h, &mut r);
        let dc = GetWindowDC(Some(h));
        let _ = PatBlt(dc, 0, 0, r.right - r.left, r.bottom - r.top, BLACKNESS);
        ReleaseDC(Some(h), dc);
    }
}
/// A window whose frame Windows no longer composes gets the old one drawn into it instead, each time it comes to the front, goes
/// behind or is renamed: between the pieces one saw a light blue border with a second set of buttons. So nothing is drawn there.
unsafe extern "system" fn frameless(h: HWND, m: u32, w: WPARAM, l: LPARAM, _id: usize, _data: usize) -> LRESULT {
    match m {
        // (0xAE and 0xAF: a themed caption and frame drawn outside of the usual message, when the title or the icon changes)
        WM_NCPAINT | 0xAE | 0xAF => {
            clear_frame(h);
            LRESULT(0)
        }
        // (-1: told, and not drawn; Windows draws it all the same when the window goes behind)
        WM_NCACTIVATE => {
            let r = DefSubclassProc(h, m, w, LPARAM(-1));
            clear_frame(h);
            r
        }
        WM_NCDESTROY => {
            let _ = RemoveWindowSubclass(h, Some(frameless), 0x464E);
            DefSubclassProc(h, m, w, l)
        }
        _ => DefSubclassProc(h, m, w, l),
    }
}
/// Whether Windows draws a frame and a shadow round the whole window.
fn framed(h: HWND, on: bool) {
    let how = if on { DWMNCRP_USEWINDOWSTYLE } else { DWMNCRP_DISABLED };
    let _ = unsafe { DwmSetWindowAttribute(h, DWMWA_NCRENDERING_POLICY, &how as *const _ as _, 4) };
    unsafe {
        if on {
            let _ = RemoveWindowSubclass(h, Some(frameless), 0x464E);
        } else {
            let _ = SetWindowSubclass(h, Some(frameless), 0x464E, 0);
        }
    }
    // (Windows throws a shadow round whatever it rounds; a whole window is rounded again by cmd::launcher::frame_look)
    if !on {
        let _ = unsafe { DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE, &DWMWCP_DONOTROUND as *const _ as _, 4) };
    }
}
/// Nothing at all where no piece stands, neither a line round the window.
fn bare(h: HWND) {
    unsafe {
        // (a blur of an empty place is Windows' way to say: this window has places that are not there)
        let none = CreateRectRgn(0, 0, -1, -1);
        let _ = DwmEnableBlurBehindWindow(h, &DWM_BLURBEHIND { dwFlags: DWM_BB_ENABLE | DWM_BB_BLURREGION, fEnable: true.into(), hRgnBlur: none, fTransitionOnMaximized: false.into() });
        let _ = DeleteObject(none.into());
        for what in [DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR] {
            let _ = DwmSetWindowAttribute(h, what, &DWMWA_COLOR_NONE as *const _ as _, 4);
        }
    }
}

thread_local!(static WORN: std::cell::RefCell<Option<(isize, Panes)>> = const { std::cell::RefCell::new(None) });

/// The window is gone: what drew under it goes too.
pub(crate) fn gone() {
    WORN.with(|w| w.borrow_mut().take());
}

/// One whole window again, as it was made; how it looks is said by the page right after (cmd::launcher::frame_look).
pub(crate) fn whole(w: &tauri::WebviewWindow) {
    gone();
    if let Ok(h) = w.hwnd() {
        framed(HWND(h.0 as _), true);
    }
    let _ = w.set_shadow(true);
}

/// The pieces of MoonCall's window (page pixels: left, top, width, height, how round); none for one whole window again. Says whether
/// Windows blurs behind them: where it does not, the page draws them of plain stone. `ask`: only that is asked.
#[tauri::command]
pub async fn call_panes(window: tauri::WebviewWindow, panes: Vec<[f64; 5]>, ask: bool) -> bool {
    if window.label() != crate::call::LABEL || panes.iter().flatten().any(|n| !n.is_finite()) {
        return false;
    }
    let (tx, rx) = tokio::sync::oneshot::channel();
    let w = window.clone();
    let _ = window.run_on_main_thread(move || {
        let _ = tx.send(lay(&w, &panes, ask));
    });
    rx.await.unwrap_or(false)
}
fn lay(w: &tauri::WebviewWindow, panes: &[[f64; 5]], ask: bool) -> bool {
    let Ok(h) = w.hwnd() else { return false };
    let (h, k) = (HWND(h.0 as _), w.scale_factor().unwrap_or(1.));
    let can = can(h);
    if ask {
        return can;
    }
    let list: Vec<[i32; 5]> = panes.iter().take(12).map(|p| p.map(|n| (n * k).round().clamp(-20_000., 20_000.) as i32)).collect();
    if list.is_empty() {
        whole(w);
        return can;
    }
    WORN.with(|worn| {
        let mut worn = worn.borrow_mut();
        let on = worn.as_ref().is_some_and(|(o, _)| *o == h.0 as isize);
        if !on {
            crate::liquid::take(w);
            let _ = w.set_effects(None);
            // Windows would throw one shadow round them all
            let _ = w.set_shadow(false);
            framed(h, false);
        }
        bare(h);
        if !can {
            *worn = None;
            return false;
        }
        if !on {
            match Panes::new(h) {
                Ok(p) => *worn = Some((h.0 as isize, p)),
                Err(e) => {
                    crate::logs::write("call", &format!("glass: {e}"));
                    return false;
                }
            }
        }
        worn.as_mut().is_some_and(|(_, p)| p.set(&list).is_ok())
    })
}
