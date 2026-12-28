//! `quiet-hand mcp --app <name>` for an AI app, `quiet-hand <pid>` for scripts.

#[cfg(target_os = "macos")]
mod serve;

#[cfg(target_os = "macos")]
const LOG_TOLD: usize = 50;

#[cfg(target_os = "macos")]
const USAGE: &str = "\
quiet-hand mcp --app <name> [--app <name> …]   serve an AI app over MCP, for these apps only
quiet-hand apps                                the apps that are open, by the names --app takes
quiet-hand check                               whether everything is ready, and what is missing
quiet-hand log                                 what was done of late
quiet-hand <pid>                               serve a script, one JSON request per line
quiet-hand --version

--app-that-runs-code <name>   as --app, for an app such as Blender that can run any code: who presses
                              it can do anything on this Mac
--look-only <name>       an app that may be read and never pressed
--do-not-ask             send, delete, pay and publish without asking the person first
--no-marks               no light around the app that is worked, and no pointer
--may-borrow-the-front   an app may be in front for a moment, for a command that is off otherwise";

#[cfg(target_os = "macos")]
fn main() -> std::process::ExitCode {
    use std::sync::Arc;

    use serve::{
        allowed::{self, Allowed},
        lines, mcp,
        store::Store,
        tools,
    };

    let mut borrow = false;
    let mut marks = true;
    let mut apps = Vec::new();
    let mut that_run_code = Vec::new();
    let mut to_look_at = Vec::new();
    let mut asks = true;
    let mut rest = Vec::new();
    let mut words = std::env::args().skip(1);
    while let Some(word) = words.next() {
        match word.as_str() {
            "--may-borrow-the-front" => borrow = true,
            "--no-marks" => marks = false,
            "--do-not-ask" => asks = false,
            "--look-only" => match words.next() {
                Some(app) => to_look_at.push(app),
                None => return wrong("--look-only needs a name"),
            },
            "--app" => match words.next() {
                Some(app) => apps.push(app),
                None => return wrong("--app needs a name"),
            },
            "--app-that-runs-code" => match words.next() {
                Some(app) => that_run_code.push(app),
                None => return wrong("--app-that-runs-code needs a name"),
            },
            _ => rest.push(word),
        }
    }
    match &rest.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["mcp"] => {
            let store = match Store::open() {
                Ok(store) => store,
                Err(error) => return failed(&format!("the folder for the ways: {error}")),
            };
            let halt = Arc::default();
            let (door, requests) = mcp::door(&halt);
            let closing = Arc::clone(&door);
            on_a_signal(move || closing.close());
            let apps = Allowed::new(apps)
                .and_what_runs_code(that_run_code)
                .and_to_look_at(to_look_at)
                .pinned();
            let mut tools = tools::MacApps::new(apps, store, halt, borrow);
            if marks {
                tools.show_marks();
            }
            tools.asks = asks;
            tools.wake_the_open_ones();
            // The first picture that is read would wait for it, up to two minutes.
            if quiet_hand::may_see_the_screen() {
                std::thread::spawn(quiet_hand::get_reader_ready);
            }
            let input = std::io::BufReader::new(std::io::stdin());
            mcp::serve(&mut tools, &door, requests, input, std::io::stdout());
        }
        // Started by the server itself, and ends with it.
        ["marks"] => quiet_hand::draw_marks(std::io::stdin()),
        ["check"] => return check(),
        ["log"] => match Store::open() {
            Ok(store) => println!("{}", store.told(LOG_TOLD)),
            Err(error) => return failed(&error.to_string()),
        },
        ["apps"] => println!("{}", tools::open_apps()),
        ["--version" | "-V"] => println!("quiet-hand {}", env!("CARGO_PKG_VERSION")),
        ["--help" | "-h"] => println!("{USAGE}"),
        [pid] => match pid.parse() {
            Ok(pid) => {
                if let Err(closed) = allowed::by_number(pid, !that_run_code.is_empty()) {
                    return failed(&closed.to_string());
                }
                match quiet_hand::Hand::on(pid) {
                    Ok(mut hand) => {
                        hand.may_borrow_the_front = borrow;
                        lines::serve(pid, hand);
                    }
                    Err(refusal) => return failed(&refusal.to_string()),
                }
            }
            Err(_) => return wrong(&format!("unknown: {pid}")),
        },
        _ => return wrong("say what to do"),
    }
    0.into()
}

/// Tells the person what works and what is missing, and asks macOS for nothing.
#[cfg(target_os = "macos")]
fn check() -> std::process::ExitCode {
    let line = |ok: bool, good: &str, bad: &str| {
        println!(
            "{} {}",
            if ok { "ok  " } else { "--  " },
            if ok { good } else { bad }
        )
    };
    println!(
        "quiet-hand {}, started by the app you see this in; that app needs the permissions",
        env!("CARGO_PKG_VERSION")
    );
    let hand = quiet_hand::permission_at_all(false);
    line(
        hand,
        "it may read and press apps",
        "it may not reach apps yet: System Settings, Privacy & Security, Accessibility, switch on the app that starts it",
    );
    let eye = quiet_hand::may_see_the_screen();
    line(
        eye,
        "it may take pictures of windows",
        "no pictures: System Settings, Privacy & Security, Screen & System Audio Recording. Only needed for what is drawn",
    );
    if eye {
        eprintln!(
            "      getting ready to read pictures; the first time that takes up to two minutes"
        );
        let ready = quiet_hand::get_reader_ready();
        line(
            ready.is_ok(),
            "it can read text in pictures",
            "macOS could not get ready to read pictures; try again later",
        );
    }
    line(
        serve::store::Store::open().is_ok(),
        "its own folder can be written",
        "its own folder cannot be written",
    );
    println!(
        "What the AI reads in an app goes to the maker of your AI. quiet-hand itself sends nothing anywhere."
    );
    if hand { 0.into() } else { 1.into() }
}

/// Asked to end, the program puts windows back first. Call it before any thread starts:
/// they all take over which signals wait for this one.
#[cfg(target_os = "macos")]
fn on_a_signal(end: impl FnOnce() + Send + 'static) {
    // Plain C calls on a set that lives as long as they do.
    let signals = unsafe {
        let mut signals = std::mem::zeroed::<libc::sigset_t>();
        libc::sigemptyset(&raw mut signals);
        for signal in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
            libc::sigaddset(&raw mut signals, signal);
        }
        libc::pthread_sigmask(libc::SIG_BLOCK, &raw const signals, std::ptr::null_mut());
        signals
    };
    std::thread::spawn(move || {
        let mut signal = 0;
        if unsafe { libc::sigwait(&raw const signals, &raw mut signal) } == 0 {
            end();
        }
    });
}

#[cfg(target_os = "macos")]
fn wrong(what: &str) -> std::process::ExitCode {
    eprintln!("{what}\n\n{USAGE}");
    2.into()
}

#[cfg(target_os = "macos")]
fn failed(what: &str) -> std::process::ExitCode {
    eprintln!("{what}");
    1.into()
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("quiet-hand works on macOS only");
}
