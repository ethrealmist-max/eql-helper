//! Where the mouse is on screen (Windows), so the overlay can stay click-through everywhere
//! except its grab bar. This only asks Windows for the cursor position - nothing in the game is touched.

/// The mouse position in physical screen pixels.
#[cfg(windows)]
pub fn cursor() -> Option<(f32, f32)> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;
    let mut p = POINT { x: 0, y: 0 };
    let ok = unsafe { GetCursorPos(&mut p) };
    (ok != 0).then_some((p.x as f32, p.y as f32))
}

#[cfg(not(windows))]
pub fn cursor() -> Option<(f32, f32)> {
    None
}
