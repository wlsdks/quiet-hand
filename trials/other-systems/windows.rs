//! usage: win-spike <pid of the app> <pid of the person's app> <state file>
use std::{env, fs, sync::{Arc, atomic::{AtomicBool, Ordering}}, thread::{sleep, spawn}, time::{Duration, Instant}};
use windows::{Win32::{Foundation::*, System::{Com::*, Threading::*}, UI::{Accessibility::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*}}, core::*};

fn window_of(pid: u32) -> HWND {
    unsafe extern "system" fn each(h: HWND, to: LPARAM) -> BOOL {
        unsafe {
            let (pid, found) = &mut *(to.0 as *mut (u32, HWND));
            let mut owner = 0;
            GetWindowThreadProcessId(h, Some(&mut owner));
            if owner == *pid && IsWindowVisible(h).as_bool() && GetWindowTextLengthW(h) > 0 { *found = h; return false.into(); }
            true.into()
        }
    }
    let mut find = (pid, HWND::default());
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&raw mut find as isize)) };
    find.1
}
/// The person comes to the front again, as a click of theirs would do it.
fn reset(person: HWND) -> bool {
    unsafe {
        let up = |key| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VK_MENU, dwFlags: key, ..Default::default() } } };
        SendInput(&[up(KEYBD_EVENT_FLAGS(0)), up(KEYEVENTF_KEYUP)], size_of::<INPUT>() as i32);
        let _ = SetForegroundWindow(person);
        sleep(Duration::from_millis(400));
        GetForegroundWindow() == person
    }
}
fn main() -> Result<()> {
    let args: Vec<String> = env::args().collect();
    let (app, person) = (window_of(args[1].parse().unwrap()), window_of(args[2].parse().unwrap()));
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
    let ui: IUIAutomation = unsafe { CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)? };
    let root = unsafe { ui.ElementFromHandle(app)? };
    let find = |name: &str, kind: UIA_CONTROLTYPE_ID| -> Result<IUIAutomationElement> { unsafe {
        let a = ui.CreatePropertyCondition(UIA_NamePropertyId, &name.into())?;
        let b = ui.CreatePropertyCondition(UIA_ControlTypePropertyId, &kind.0.into())?;
        root.FindFirst(TreeScope_Descendants, &ui.CreateAndCondition(&a, &b)?)
    } };
    for _ in 0..40 { if find("Add", UIA_ButtonControlTypeId).is_ok() { break } sleep(Duration::from_millis(250)); }
    let state = || fs::read_to_string(&args[3]).unwrap_or_default().trim().chars().take(150).collect::<String>();
    let trial = |name: &str, act: &dyn Fn() -> Result<()>| {
        let ready = reset(person);
        let on = Arc::new(AtomicBool::new(true));
        let (watch, p) = (Arc::clone(&on), person.0 as isize);
        let watcher = spawn(move || {
            let (mut away, began) = (Vec::new(), Instant::now());
            let mut last = p;
            while watch.load(Ordering::Relaxed) {
                let now = unsafe { GetForegroundWindow() }.0 as isize;
                if now != last { away.push((began.elapsed().as_millis(), if now == p { "person" } else if now == 0 { "none" } else { "other" })); last = now; }
                sleep(Duration::from_millis(1));
            }
            away
        });
        let did = act();
        sleep(Duration::from_millis(700));
        on.store(false, Ordering::Relaxed);
        println!("{name:44} ready {ready} did {:?}  front moved {:?}\n      {}", did.map_err(|e| e.message()), watcher.join().unwrap(), state());
    };
    let quiet = |act: &dyn Fn() -> Result<()>| unsafe {
        let was = GetWindowLongPtrW(app, GWL_EXSTYLE);
        SetWindowLongPtrW(app, GWL_EXSTYLE, was | WS_EX_NOACTIVATE.0 as isize);
        let done = act(); sleep(Duration::from_millis(150));
        SetWindowLongPtrW(app, GWL_EXSTYLE, was); done
    };
    let write = |text: &str| -> Result<()> { unsafe { find("Name", UIA_EditControlTypeId)?.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)?.SetValue(&text.into()) } };
    let invoke = || unsafe { find("Add", UIA_ButtonControlTypeId)?.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)?.Invoke() };
    let default = || unsafe { find("Add", UIA_ButtonControlTypeId)?.GetCurrentPatternAs::<IUIAutomationLegacyIAccessiblePattern>(UIA_LegacyIAccessiblePatternId)?.DoDefaultAction() };
    let toggle = || unsafe { find("Shared", UIA_CheckBoxControlTypeId)?.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId)?.Toggle() };
    let click = || unsafe {
        let r = find("Add", UIA_ButtonControlTypeId)?.CurrentBoundingRectangle()?; let mut at = POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 };
        let mut to = HWND::default(); let _ = EnumChildWindows(Some(app), Some(render), LPARAM(&raw mut to as isize));
        let own = find("Add", UIA_ButtonControlTypeId)?.CurrentNativeWindowHandle()?;
        let to = if !to.is_invalid() { to } else if !own.is_invalid() { own } else { app };
        let _ = windows::Win32::Graphics::Gdi::ScreenToClient(to, &mut at); let l = LPARAM(((at.y as isize) << 16) | (at.x as isize & 0xffff));
        PostMessageW(Some(to), WM_LBUTTONDOWN, WPARAM(1), l)?; PostMessageW(Some(to), WM_LBUTTONUP, WPARAM(0), l) };
    for round in 1..=2 {
        println!("--- round {round}");
        trial("quiet write", &|| quiet(&|| write("A")));
        trial("quiet Invoke", &|| quiet(&invoke));
        trial("quiet Toggle", &|| quiet(&toggle));
        trial("quiet write", &|| quiet(&|| write("B")));
        trial("DoDefaultAction", &default);
        trial("quiet write", &|| quiet(&|| write("C")));
        trial("quiet DoDefaultAction", &|| quiet(&default));
        trial("quiet write", &|| quiet(&|| write("D")));
        trial("quiet posted click", &|| quiet(&click));
    }
    let mut took: Vec<u128> = (0..30).map(|_| { let t = Instant::now(); unsafe { let c = ui.CreateTrueCondition().unwrap(); let q = ui.CreateCacheRequest().unwrap();
        for p in [UIA_NamePropertyId, UIA_ControlTypePropertyId, UIA_ValueValuePropertyId, UIA_IsEnabledPropertyId, UIA_HasKeyboardFocusPropertyId] { q.AddProperty(p).unwrap(); }
        let all = root.FindAllBuildCache(TreeScope_Descendants, &c, &q).unwrap(); if took_none(&all) { println!("empty") } } t.elapsed().as_micros() }).collect();
    took.sort(); println!("a whole look: median {} us, worst {} us", took[15], took[29]);
    Ok(())
}
unsafe extern "system" fn render(h: HWND, to: LPARAM) -> BOOL {
    let mut name = [0u16; 64]; let n = unsafe { GetClassNameW(h, &mut name) } as usize;
    if String::from_utf16_lossy(&name[..n]).starts_with("Chrome_RenderWidgetHostHWND") { unsafe { *(to.0 as *mut HWND) = h }; return false.into(); }
    true.into()
}
fn took_none(all: &IUIAutomationElementArray) -> bool { unsafe { all.Length().unwrap_or(0) == 0 } }
