//! A line-by-line door to the hand, for trials and for other languages.
//! `quiet-hand <pid>` reads one JSON request per line: `{"look":true}` or an
//! act such as `{"act":"press","part":12}`.

#[cfg(target_os = "macos")]
fn main() -> std::process::ExitCode {
    use std::io::{BufRead, Write};

    use quiet_hand::{Act, Hand, as_text, report_as_text};
    use serde_json::{Value, json};

    let Some(pid) = std::env::args()
        .skip(1)
        .find(|a| !a.starts_with("--"))
        .and_then(|p| p.parse().ok())
    else {
        eprintln!("usage: quiet-hand <pid>");
        return 2.into();
    };
    let mut hand = match Hand::on(pid) {
        Ok(hand) => hand,
        Err(refusal) => {
            eprintln!("{refusal}");
            return 1.into();
        }
    };
    hand.may_borrow_the_front = std::env::args().any(|a| a == "--may-borrow-the-front");
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let answer: Value = match serde_json::from_str::<Value>(&line) {
            Ok(v) if v.get("look").is_some() => match hand.look() {
                Ok(look) => json!({"text": as_text(&look), "parts": look.parts.len(),
                    "cut_short": look.cut_short, "took_ms": look.took_ms}),
                Err(refusal) => said(&refusal),
            },
            Ok(v) if v.get("picture").is_some() => {
                let file = v["picture"].as_str().unwrap_or_default();
                match quiet_hand::picture(pid, std::path::Path::new(file)) {
                    Ok((width, height)) => {
                        json!({"picture": file, "width": width, "height": height})
                    }
                    Err(refusal) => said(&refusal),
                }
            }
            Ok(v) => match serde_json::from_value::<Act>(v) {
                Ok(act) => match hand.act(&act) {
                    Ok(report) => {
                        let mut answer = json!(report);
                        answer["told"] = report_as_text(&report).into();
                        answer
                    }
                    Err(refusal) => said(&refusal),
                },
                Err(error) => json!({"error": error.to_string()}),
            },
            Err(error) => json!({"error": error.to_string()}),
        };
        if writeln!(out, "{answer}")
            .and_then(|()| out.flush())
            .is_err()
        {
            break;
        }
    }
    0.into()
}

/// The refusal as data and in words.
#[cfg(target_os = "macos")]
fn said(refusal: &quiet_hand::Refusal) -> serde_json::Value {
    let mut answer = serde_json::json!(refusal);
    answer["told"] = refusal.to_string().into();
    answer
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("quiet-hand works on macOS only so far");
}
