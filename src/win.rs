//! Click-through da janela do overlay via Win32.
//!
//! O `with_mouse_passthrough` do winit liga WS_EX_LAYERED sem chamar
//! SetLayeredWindowAttributes, e com o renderizador OpenGL a janela fica
//! invisível. Aqui ligamos os estilos e definimos a opacidade da camada, o que
//! mantém a transparência por pixel e deixa os cliques passarem.
//!
//! Alguns drivers descartam o alfa do OpenGL em janelas em camadas, e o fundo
//! aparece preto cobrindo o monitor. Por isso o fundo também é pintado com uma
//! cor-chave (`KEY_RGB`) que o Windows apaga, com ou sem alfa.

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetWindowLongPtrW, LWA_ALPHA, LWA_COLORKEY, SetLayeredWindowAttributes,
    SetWindowLongPtrW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TRANSPARENT,
};

/// Cor do fundo que o Windows torna transparente. Quase preta: onde o alfa
/// funciona, o resto da cor some (alfa 0); onde não funciona, a chave apaga.
pub const KEY_RGB: [u8; 3] = [1, 0, 1];
const KEY_COLORREF: u32 = KEY_RGB[0] as u32 | (KEY_RGB[1] as u32) << 8 | (KEY_RGB[2] as u32) << 16;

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
            SetLayeredWindowAttributes(h, KEY_COLORREF, 255, LWA_ALPHA | LWA_COLORKEY);
        }
    }
}

/// Nome do mutex que impede duas cópias abertas (o instalador usa o mesmo
/// nome para pedir que o app seja fechado antes de atualizar).
pub const INSTANCE_MUTEX: &str = "LeagueVoiceOverlay.SingleInstance";

/// `false` se outra cópia do app já está rodando. O mutex fica aberto até o
/// processo terminar.
pub fn acquire_single_instance() -> bool {
    use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
    use windows_sys::Win32::System::Threading::CreateMutexW;
    let name: Vec<u16> = INSTANCE_MUTEX.encode_utf16().chain(Some(0)).collect();
    unsafe {
        let h = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        !(h.is_null() || GetLastError() == ERROR_ALREADY_EXISTS)
    }
}
