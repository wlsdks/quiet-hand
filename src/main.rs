//! `quiet-hand mcp --app <name>` for an AI app, `quiet-hand <pid>` for scripts.

#[cfg(target_os = "macos")]
mod serve;

#[cfg(target_os = "macos")]
const USAGE: &str = "\
quiet-hand mcp --app <name> [--app <name> …]   serve an AI app over MCP, for these apps only
quiet-hand apps                                the apps that are open, by the names --app takes
quiet-hand <pid>                               serve a script, one JSON request per line
quiet-hand --version

--may-borrow-the-front   an app may be in front for a moment, for a command that is off otherwise";

#[cfg(target_os = "macos")]
fn main() -> std::process::ExitCode {
    use serve::{allowed::Allowed, lines, mcp, store::Store, tools};

    let mut borrow = false;
    let mut apps = Vec::new();
    let mut rest = Vec::new();
    let mut words = std::env::args().skip(1);
    while let Some(word) = words.next() {
        match word.as_str() {
            "--may-borrow-the-front" => borrow = true,
            "--app" => match words.next() {
                Some(app) => apps.push(app),
                None => return wrong("--app needs a name"),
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
            let halt = std::sync::Arc::default();
            let mut tools = tools::MacApps::new(
                Allowed::new(apps),
                store,
                std::sync::Arc::clone(&halt),
                borrow,
            );
            tools.wake_the_open_ones();
            let input = std::io::BufReader::new(std::io::stdin());
            mcp::serve(&mut tools, &halt, input, std::io::stdout());
        }
        ["apps"] => println!("{}", tools::open_apps()),
        ["--version" | "-V"] => println!("quiet-hand {}", env!("CARGO_PKG_VERSION")),
        ["--help" | "-h"] => println!("{USAGE}"),
        [pid] => match pid.parse() {
            Ok(pid) => match quiet_hand::Hand::on(pid) {
                Ok(mut hand) => {
                    hand.may_borrow_the_front = borrow;
                    lines::serve(pid, hand);
                }
                Err(refusal) => return failed(&refusal.to_string()),
            },
            Err(_) => return wrong(&format!("unknown: {pid}")),
        },
        _ => return wrong("say what to do"),
    }
    0.into()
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
