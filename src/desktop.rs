//! Windows client handoff and single-window snapshots. No mailbox APIs.
use super::Target;
use windows::{
    Win32::{
        Foundation::{CloseHandle, HWND, LPARAM, RECT},
        Graphics::Gdi::*,
        Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow},
        System::{Com::*, Threading::*},
        UI::WindowsAndMessaging::*,
    },
    core::{BOOL, HSTRING, PWSTR},
};

pub fn outlook(path: &std::path::Path) -> bool {
    let path = HSTRING::from(path.as_os_str());
    // Use a dedicated MTA so the application's existing apartment is unchanged.
    std::thread::spawn(move || unsafe {
        if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
            return false;
        }
        let open = || -> windows::core::Result<bool> {
            use windows::{
                Storage::StorageFile,
                System::{Launcher, LauncherOptions},
            };
            let file = StorageFile::GetFileFromPathAsync(&path)?.get()?;
            let options = LauncherOptions::new()?;
            options.SetTargetApplicationPackageFamilyName(&HSTRING::from(
                "Microsoft.OutlookForWindows_8wekyb3d8bbwe",
            ))?;
            Launcher::LaunchFileWithOptionsAsync(&file, &options)?.get()
        };
        let result = open();
        #[cfg(test)]
        eprintln!("Activation {result:?}");
        let ok = result.unwrap_or(false);
        CoUninitialize();
        ok
    })
    .join()
    .unwrap_or(false)
}

fn identify(hwnd: HWND) -> Option<Target> {
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            return None;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut path = [0; 1024];
        let mut len = path.len() as u32;
        let result = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(handle);
        result.ok()?;
        let path = String::from_utf16_lossy(&path[..len as usize]);
        let exe = path.rsplit('\\').next()?.to_ascii_lowercase();
        let profile = match exe.as_str() {
            "olk.exe" => 1,
            "outlook.exe" => 0,
            "chrome.exe" | "msedge.exe" | "firefox.exe" | "brave.exe" | "opera.exe"
            | "vivaldi.exe" => 2,
            _ => return None,
        };
        let mut buf = [0; 512];
        let count = GetWindowTextW(hwnd, &mut buf);
        if count <= 0 {
            return None;
        }
        Some(Target {
            handle: hwnd.0 as usize,
            pid,
            profile,
            exe,
            title: String::from_utf16_lossy(&buf[..count as usize]),
        })
    }
}
pub fn windows_for(profile: usize) -> Vec<Target> {
    unsafe extern "system" fn visit(hwnd: HWND, param: LPARAM) -> BOOL {
        if let Some(target) = identify(hwnd) {
            // EnumWindows invokes this synchronously on the calling thread.
            unsafe {
                (&mut *(param.0 as *mut Vec<Target>)).push(target);
            }
        }
        BOOL(1)
    }
    let mut targets: Vec<Target> = vec![];
    unsafe {
        let _ = EnumWindows(
            Some(visit),
            LPARAM((&mut targets as *mut Vec<Target>) as isize),
        );
    }
    targets.retain(|t| t.profile == profile);
    targets.sort_by_key(|t| !t.title.to_lowercase().contains("gmail"));
    targets
}

pub fn snapshot(target: &Target) -> Option<image::RgbaImage> {
    let hwnd = HWND(target.handle as *mut _);
    if &identify(hwnd)? != target {
        return None;
    }
    unsafe {
        let mut rect = RECT::default();
        GetWindowRect(hwnd, &mut rect).ok()?;
        let (w, h) = (
            rect.right.checked_sub(rect.left)?,
            rect.bottom.checked_sub(rect.top)?,
        );
        if !(1..=8192).contains(&w) || !(1..=8192).contains(&h) || w * h > 16_000_000 {
            return None;
        }
        let mut buf = vec![0u8; (w * h * 4) as usize];
        let src = GetWindowDC(Some(hwnd));
        if src.is_invalid() {
            return None;
        }
        let dc = CreateCompatibleDC(Some(src));
        let bmp = CreateCompatibleBitmap(src, w, h);
        let _ = ReleaseDC(Some(hwnd), src);
        let ok = if !dc.is_invalid() && !bmp.is_invalid() {
            let old = SelectObject(dc, bmp.into());
            let drawn = PrintWindow(hwnd, dc, PRINT_WINDOW_FLAGS(2)).as_bool();
            SelectObject(dc, old);
            let mut info = BITMAPINFO {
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
            drawn
                && GetDIBits(
                    dc,
                    bmp,
                    0,
                    h as u32,
                    Some(buf.as_mut_ptr().cast()),
                    &mut info,
                    DIB_RGB_COLORS,
                ) == h
        } else {
            false
        };
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(dc);
        if !ok || &identify(hwnd)? != target {
            return None;
        }
        for px in buf.chunks_exact_mut(4) {
            px.swap(0, 2);
            px[3] = 255;
        }
        if buf.chunks_exact(4).all(|p| p == &buf[..4]) {
            return None;
        }
        image::RgbaImage::from_raw(w as u32, h as u32, buf)
    }
}

#[test]
#[ignore = "Requires an interactive Windows desktop with New Outlook installed"]
fn open_and_capture_test_eml() {
    use std::io::Write;
    let mut tmp = tempfile::Builder::new().suffix(".eml").tempfile().unwrap();
    let marker = format!("MailDeck local preview {}", std::process::id());
    write!(tmp,"From: Test <test@example.invalid>\r\nSubject: {marker}\r\nMIME-Version: 1.0\r\nContent-Type: text/html; charset=utf-8\r\n\r\n<html><body><h1>{marker}</h1><table><tr><td>One</td><td>Two</td></tr></table></body></html>").unwrap();
    let path = tmp.into_temp_path();
    assert!(outlook(&path), "Activation failed");
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(500));
        if let Some(t) = windows_for(1)
            .into_iter()
            .find(|t| t.title.contains(&marker))
        {
            std::thread::sleep(std::time::Duration::from_millis(1200));
            let shot = snapshot(&t);
            if identify(HWND(t.handle as *mut _)).as_ref() == Some(&t) {
                unsafe {
                    let _ = PostMessageW(
                        Some(HWND(t.handle as *mut _)),
                        WM_CLOSE,
                        windows::Win32::Foundation::WPARAM(0),
                        LPARAM(0),
                    );
                }
            }
            let shot = shot.expect("No window pixels");
            println!("New Outlook captured {} × {}", shot.width(), shot.height());
            return;
        }
    }
    panic!("Outlook did not show a dedicated window for the test message");
}
