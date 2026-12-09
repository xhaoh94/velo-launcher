//! Follow the active virtual desktop when the launcher is shown.
//!
//! Windows keeps a hidden window on the virtual desktop where it last
//! appeared. If the user switches desktops and presses the hotkey, activating
//! that hidden window raises it on the old desktop and the user sees nothing.
//! The public `IVirtualDesktopManager` API can only move a window to a *known*
//! desktop id, so this module resolves the desktop the user is looking at from
//! the window under the cursor, then the foreground window, then any window the
//! manager reports on the current desktop.

use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::Win32::UI::Shell::{IVirtualDesktopManager, VirtualDesktopManager};
use windows::core::{GUID, Result};
use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT};
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GA_ROOT, GetAncestor, GetCursorPos, GetForegroundWindow, GetWindowThreadProcessId,
    WindowFromPoint,
};
use windows_sys::core::BOOL;

use super::window::NativeWindow;

/// Moves `window` to the active virtual desktop when it is not already there.
///
/// Returns `true` only when a move was attempted and succeeded. Any COM or
/// window-lookup failure returns `false`, so the caller still activates the
/// window the usual way.
pub fn follow_cursor_desktop(window: NativeWindow) -> bool {
    // SAFETY: outputs are stack-local; handles come from synchronous calls and
    // stay valid for the duration of their use below.
    unsafe {
        // The Slint UI thread usually owns an apartment already (drag/drop,
        // dialogs). RPC_E_CHANGED_MODE still leaves COM usable for the in-proc
        // manager, so initialization errors are intentionally ignored.
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let Ok(manager): Result<IVirtualDesktopManager> =
            CoCreateInstance(&VirtualDesktopManager, None, CLSCTX_ALL)
        else {
            return false;
        };
        let hwnd = windows::Win32::Foundation::HWND(window.hwnd());
        // Same-desktop windows need no move; skip enumeration in that case.
        if manager
            .IsWindowOnCurrentVirtualDesktop(hwnd)
            .is_ok_and(|current| current.as_bool())
        {
            return false;
        }
        let self_pid = GetCurrentProcessId();
        let Some(target) = active_desktop(&manager, self_pid) else {
            return false;
        };
        manager.MoveWindowToDesktop(hwnd, &target).is_ok()
    }
}

/// Resolves the desktop the user is looking at through progressively broader
/// window sources. Every step skips this process so the hidden launcher, which
/// still lives on the stale desktop, never becomes the target.
fn active_desktop(manager: &IVirtualDesktopManager, self_pid: u32) -> Option<GUID> {
    // SAFETY: all windows are borrowed handles; buffers live on the stack.
    unsafe {
        let mut point = POINT::default();
        if GetCursorPos(&mut point) != 0
            && let Some(id) = desktop_of(manager, WindowFromPoint(point), self_pid)
        {
            return Some(id);
        }
        if let Some(id) = desktop_of(manager, GetForegroundWindow(), self_pid) {
            return Some(id);
        }
    }
    desktop_on_current(manager, self_pid)
}

/// Returns the virtual desktop id of `hwnd`'s top-level owner, unless it
/// belongs to this process or to no virtual desktop (e.g. the taskbar).
fn desktop_of(manager: &IVirtualDesktopManager, hwnd: HWND, self_pid: u32) -> Option<GUID> {
    let root = root_window(hwnd)?;
    // SAFETY: `root` is a live top-level handle.
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(root, &mut pid) };
    if pid == 0 || pid == self_pid {
        return None;
    }
    // SAFETY: querying a borrowed, live handle.
    unsafe {
        manager
            .GetWindowDesktopId(windows::Win32::Foundation::HWND(root))
            .ok()
    }
}

/// Enumerates top-level windows for the first one the manager reports on the
/// current desktop. This yields the active desktop id even when both the cursor
/// and the foreground window sit on the desktop background.
fn desktop_on_current(manager: &IVirtualDesktopManager, self_pid: u32) -> Option<GUID> {
    struct Search {
        manager: IVirtualDesktopManager,
        self_pid: u32,
        found: Option<GUID>,
    }

    unsafe extern "system" fn visit(hwnd: HWND, lparam: LPARAM) -> BOOL {
        // SAFETY: EnumWindows passes back the pointer provided below.
        let search = unsafe { &mut *(lparam as *mut Search) };
        if let Some(root) = root_window(hwnd) {
            // SAFETY: `root` is a live handle from the enumeration callback.
            let mut pid = 0u32;
            unsafe { GetWindowThreadProcessId(root, &mut pid) };
            if pid != 0 && pid != search.self_pid {
                // SAFETY: synchronous queries on a borrowed, live handle.
                unsafe {
                    let root = windows::Win32::Foundation::HWND(root);
                    if search
                        .manager
                        .IsWindowOnCurrentVirtualDesktop(root)
                        .is_ok_and(|on| on.as_bool())
                        && let Ok(id) = search.manager.GetWindowDesktopId(root)
                    {
                        search.found = Some(id);
                        return 0;
                    }
                }
            }
        }
        1
    }

    let mut search = Search {
        manager: manager.to_owned(),
        self_pid,
        found: None,
    };
    // SAFETY: `search` outlives the synchronous enumeration.
    unsafe { EnumWindows(Some(visit), &mut search as *mut _ as LPARAM) };
    search.found
}

fn root_window(hwnd: HWND) -> Option<HWND> {
    if hwnd.is_null() {
        return None;
    }
    // SAFETY: `hwnd` is a candidate window handle reported by the shell.
    let root = unsafe { GetAncestor(hwnd, GA_ROOT) };
    Some(if root.is_null() { hwnd } else { root })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn null_window_has_no_root() {
        assert!(root_window(std::ptr::null_mut()).is_none());
    }
}
