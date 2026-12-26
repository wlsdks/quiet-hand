//! A line-by-line door to one app, for trials and for other languages: one JSON
//! request per line, `{"look":true}` or an act such as `{"act":"press","part":12}`.

use std::io::{BufRead, Write};

use quiet_hand::{Act, Hand, Keep, Refusal, Way, as_text, report_as_text};
use serde_json::{Value, json};

pub fn serve(pid: i32, mut hand: Hand) {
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
            Ok(v) if v.get("steps").is_some() => json!({"steps": hand.steps()}),
            Ok(v) if v.get("forget_steps").is_some() => {
                hand.forget_steps();
                json!({"steps": []})
            }
            Ok(mut v) if v.get("keep_way").is_some() => {
                match serde_json::from_value::<Keep>(v["keep_way"].take()) {
                    Ok(k) => match hand.keep_way(&k) {
                        Ok(way) => json!({"way": way}),
                        Err(stop) => json!({"stop": stop, "told": stop.to_string()}),
                    },
                    Err(error) => json!({"error": error.to_string()}),
                }
            }
            Ok(mut v) if v.get("go").is_some() => {
                let with = serde_json::from_value(v["with"].take()).unwrap_or_default();
                match serde_json::from_value::<Way>(v["go"].take()) {
                    Ok(way) => {
                        let went = hand.go(&way, &with);
                        let mut answer = json!(went);
                        answer["told"] = went.to_string().into();
                        answer
                    }
                    Err(error) => json!({"error": error.to_string()}),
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
}

/// The refusal as data and in words.
fn said(refusal: &Refusal) -> Value {
    let mut answer = json!(refusal);
    answer["told"] = refusal.to_string().into();
    answer
}
