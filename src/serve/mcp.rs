//! MCP over standard input and output, tools only: one JSON message per line.
//! Clients of 2026-07-28 say their version with each request, those before it shake
//! hands first. Both are served.

use std::{
    io::{BufRead, Write},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
};

use serde_json::{Value, json};

const STATELESS: &str = "2026-07-28";
const WITH_HANDSHAKE: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const SERVER: &str = "io.modelcontextprotocol/serverInfo";
/// The tools are the same as long as the program runs.
const GOOD_FOR_MS: u64 = 3_600_000;

const NO_SUCH_METHOD: i64 = -32601;
const BAD_REQUEST: i64 = -32602;
const NOT_THIS_VERSION: i64 = -32022;

/// What a tool answers.
pub struct Answer {
    pub content: Value,
    pub failed: bool,
}

impl Answer {
    pub fn text(text: impl Into<String>) -> Self {
        Self {
            content: json!({"type": "text", "text": text.into()}),
            failed: false,
        }
    }
    pub fn failed(text: impl std::fmt::Display) -> Self {
        Self {
            failed: true,
            ..Self::text(text.to_string())
        }
    }
}

pub trait Tools {
    fn instructions(&self) -> String;
    fn list(&self) -> Value;
    /// `None` if there is no such tool.
    fn call(&mut self, name: &str, arguments: Value) -> Option<Answer>;
}

/// Serves until the client closes the input. `halt` is set while a call that the client
/// has given up is still at work.
pub fn serve(
    tools: &mut impl Tools,
    halt: &Arc<AtomicBool>,
    input: impl BufRead + Send + 'static,
    mut out: impl Write,
) {
    let (send, requests) = mpsc::channel::<Value>();
    // The request at work, and those that were given up before their turn.
    let at_work: Arc<Mutex<(Option<Value>, Vec<Value>)>> = Arc::default();
    let (watched, stop) = (Arc::clone(&at_work), Arc::clone(halt));
    std::thread::spawn(move || {
        for line in input.lines().map_while(Result::ok) {
            let message = serde_json::from_str(&line).unwrap_or(Value::Null);
            if message["method"] == "notifications/cancelled" {
                let id = message["params"]["requestId"].clone();
                let mut at_work = watched.lock().unwrap_or_else(|e| e.into_inner());
                if at_work.0.as_ref() == Some(&id) {
                    stop.store(true, Ordering::Relaxed);
                }
                at_work.1.push(id);
            } else if send.send(message).is_err() {
                return;
            }
        }
        // Nobody listens any more, so nothing more shall be pressed.
        stop.store(true, Ordering::Relaxed);
    });
    let given_up = |id: &Value, next: Option<Value>| {
        let mut at_work = at_work.lock().unwrap_or_else(|e| e.into_inner());
        at_work.0 = next;
        let known = at_work.1.len();
        at_work.1.retain(|gone| gone != id);
        at_work.1.len() < known
    };
    for message in requests {
        let Some(id) = message.get("id").cloned() else {
            continue;
        };
        if given_up(&id, Some(id.clone())) {
            continue;
        }
        let mut answer = answer(tools, &message);
        if given_up(&id, None) {
            halt.store(false, Ordering::Relaxed);
            continue;
        }
        answer["jsonrpc"] = "2.0".into();
        answer["id"] = id;
        if writeln!(out, "{answer}")
            .and_then(|()| out.flush())
            .is_err()
        {
            return;
        }
    }
}

fn answer(tools: &mut impl Tools, message: &Value) -> Value {
    let params = &message["params"];
    let version = params["_meta"][VERSION].as_str();
    let stateless = version.is_some();
    if let Some(asked) = version
        && asked != STATELESS
        && !WITH_HANDSHAKE.contains(&asked)
    {
        let mut supported = vec![STATELESS];
        supported.extend(WITH_HANDSHAKE);
        return json!({"error": {"code": NOT_THIS_VERSION, "message": "Unsupported protocol version",
            "data": {"supported": supported, "requested": asked}}});
    }
    let server = json!({"name": "quiet-hand", "version": env!("CARGO_PKG_VERSION")});
    let mut result = match message["method"].as_str().unwrap_or_default() {
        "server/discover" => {
            json!({"supportedVersions": [STATELESS], "capabilities": {"tools": {}},
            "instructions": tools.instructions(), "ttlMs": GOOD_FOR_MS, "cacheScope": "private"})
        }
        "initialize" => {
            let asked = params["protocolVersion"].as_str().unwrap_or_default();
            let known = WITH_HANDSHAKE.into_iter().find(|v| *v == asked);
            json!({"protocolVersion": known.unwrap_or(WITH_HANDSHAKE[0]), "capabilities": {"tools": {}},
                "serverInfo": server, "instructions": tools.instructions()})
        }
        "ping" => json!({}),
        "tools/list" if stateless => {
            json!({"tools": tools.list(), "ttlMs": GOOD_FOR_MS, "cacheScope": "private"})
        }
        "tools/list" => json!({"tools": tools.list()}),
        "tools/call" => {
            let name = params["name"].as_str().unwrap_or_default();
            match tools.call(name, params["arguments"].clone()) {
                Some(done) => json!({"content": [done.content], "isError": done.failed}),
                None => return error(BAD_REQUEST, &format!("Unknown tool: {name}")),
            }
        }
        other => return error(NO_SUCH_METHOD, &format!("Method not found: {other}")),
    };
    if stateless {
        result["resultType"] = "complete".into();
        result["_meta"] = json!({SERVER: server});
    }
    json!({"result": result})
}

fn error(code: i64, message: &str) -> Value {
    json!({"error": {"code": code, "message": message}})
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    struct Echo;
    impl Tools for Echo {
        fn instructions(&self) -> String {
            "how".into()
        }
        fn list(&self) -> Value {
            json!([{"name": "echo"}])
        }
        fn call(&mut self, name: &str, arguments: Value) -> Option<Answer> {
            (name == "echo").then(|| Answer::text(arguments["say"].as_str().unwrap_or_default()))
        }
    }
    fn answers(requests: &[Value]) -> Vec<Value> {
        let input: String = requests.iter().map(|r| format!("{r}\n")).collect();
        let mut out = Vec::new();
        serve(&mut Echo, &Arc::default(), Cursor::new(input), &mut out);
        let lines = String::from_utf8(out).unwrap();
        lines
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    #[test]
    fn an_older_client_shakes_hands() {
        let got = answers(&[
            json!({"id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18"}}),
            json!({"method": "notifications/initialized"}),
            json!({"id": 2, "method": "tools/call", "params": {"name": "echo", "arguments": {"say": "hi"}}}),
        ]);
        assert_eq!(got.len(), 2);
        assert_eq!(got[0]["result"]["protocolVersion"], "2025-06-18");
        assert_eq!(got[1]["result"]["content"][0]["text"], "hi");
        assert!(got[1]["result"].get("resultType").is_none());
    }

    #[test]
    fn a_client_of_today_asks_what_there_is() {
        let meta = json!({VERSION: STATELESS});
        let got = answers(&[
            json!({"id": "a", "method": "server/discover", "params": {"_meta": meta}}),
            json!({"id": "b", "method": "tools/list", "params": {"_meta": meta}}),
        ]);
        assert_eq!(got[0]["result"]["supportedVersions"][0], STATELESS);
        assert_eq!(got[0]["result"]["instructions"], "how");
        assert_eq!(got[1]["result"]["resultType"], "complete");
        assert!(got[1]["result"]["ttlMs"].is_u64());
    }

    #[test]
    fn what_is_not_known_is_an_error_and_the_next_request_is_served() {
        let odd = json!({VERSION: "1900-01-01"});
        let got = answers(&[
            json!({"id": 1, "method": "tools/list", "params": {"_meta": odd}}),
            json!({"id": 2, "method": "tools/call", "params": {"name": "rm"}}),
            json!({"id": 3, "method": "resources/list"}),
            json!({"id": 4, "method": "ping"}),
        ]);
        let code = |n: usize| got[n]["error"]["code"].as_i64();
        assert_eq!(code(0), Some(NOT_THIS_VERSION));
        assert_eq!(
            (code(1), code(2)),
            (Some(BAD_REQUEST), Some(NO_SUCH_METHOD))
        );
        assert_eq!(got[3]["result"], json!({}));
    }
}
