//! XInput on Windows, with the Guide button: the public `XInputGetState` leaves it out, so the
//! state is read through `XInputGetStateEx` where the system has it.

use std::sync::OnceLock;
pub use windows_sys::Win32::UI::Input::XboxController::*;

pub fn prompt_style() -> u8 { 2 }
pub fn poll_disconnected() -> bool { false }
pub fn initial_sample_active() -> bool { false }

/// `XInputGetStateEx`'s state: `XINPUT_STATE` and a reserved word it may write.
#[repr(C)]
struct StateEx {
    state: XINPUT_STATE,
    reserved: u32,
}
type GetStateEx = unsafe extern "system" fn(u32, *mut StateEx) -> u32;

/// `XInputGetStateEx`: exported by number only (100), and undocumented, so it may be missing.
fn get_state_ex() -> Option<GetStateEx> {
    static EX: OnceLock<Option<GetStateEx>> = OnceLock::new();
    *EX.get_or_init(|| {
        use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
        let name: Vec<u16> = "xinput1_4.dll".encode_utf16().chain(std::iter::once(0)).collect();
        let f = unsafe {
            let lib = LoadLibraryExW(name.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
            if lib.is_null() {
                None
            } else {
                // (An ordinal is given in place of the name's address.)
                GetProcAddress(lib, 100 as *const u8).map(|p| std::mem::transmute::<_, GetStateEx>(p))
            }
        };
        if f.is_none() {
            crate::info!("controller: no XInputGetStateEx here: an Xbox controller's Guide button is not seen (hold View and Menu instead)");
        }
        f
    })
}

/// `XInputGetState`, its buttons with the Guide button (`panel::XINPUT_GUIDE`) where the system
/// tells it.
///
/// # Safety
/// `out` must be valid for a write.
#[allow(non_snake_case)]
pub unsafe fn XInputGetState(index: u32, out: *mut XINPUT_STATE) -> u32 {
    let Some(ex) = get_state_ex() else {
        return unsafe { windows_sys::Win32::UI::Input::XboxController::XInputGetState(index, out) };
    };
    let mut s: StateEx = unsafe { std::mem::zeroed() };
    let r = unsafe { ex(index, &mut s) };
    if r == 0 {
        unsafe { *out = s.state };
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The system's XInput has the call, and it takes our buffer: every slot answers either
    /// connected (0) or not connected (1167), and a slot out of range is refused.
    #[test]
    fn the_guide_button_call_is_there() {
        assert!(get_state_ex().is_some());
        let mut s: XINPUT_STATE = unsafe { std::mem::zeroed() };
        for i in 0..4 {
            let r = unsafe { XInputGetState(i, &mut s) };
            assert!(r == 0 || r == 1167, "slot {i}: {r}");
        }
        assert_ne!(unsafe { XInputGetState(4, &mut s) }, 0);
    }
}
