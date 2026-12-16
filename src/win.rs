//! Click-through da janela do overlay via Win32.
//!
//! O `with_mouse_passthrough` do winit liga WS_EX_LAYERED sem chamar
//! SetLayeredWindowAttributes, e com o renderizador OpenGL a janela fica
//! invisível. Aqui ligamos os estilos e definimos a opacidade da camada, o que
//! mantém a transparência por pixel e deixa os cliques passarem.

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetWindowLongPtrW, LWA_ALPHA, SetLayeredWindowAttributes, SetWindowLongPtrW,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TRANSPARENT,
};

#[derive(Clone, Copy)]
pub struct Hwnd(pub isize);

pub fn hwnd_of(handle: &impl raw_window_handle::HasWindowHandle) -> Option<Hwnd> {
    match handle.window_handle().ok()?.as_raw() {
        raw_window_handle::RawWindowHandle::Win32(h) => Some(Hwnd(h.hwnd.get())),
        _ => None,
    }
}

/// Barato: só escreve quando o estilo atual difere. O winit reescreve o
/// estilo estendido quando a janela muda, então chamamos a cada frame.
pub fn set_click_through(hwnd: Hwnd, on: bool) {
    let h = hwnd.0 as HWND;
    unsafe {
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
        let mut new = ex | WS_EX_LAYERED as isize;
        let pass = (WS_EX_TRANSPARENT | WS_EX_NOACTIVATE) as isize;
        if on {
            new |= pass;
        } else {
            new &= !pass;
        }
        if new != ex {
            SetWindowLongPtrW(h, GWL_EXSTYLE, new);
            SetLayeredWindowAttributes(h, 0, 255, LWA_ALPHA);
        }
    }
}
