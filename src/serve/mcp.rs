//! MCP over standard input and output, tools only: one JSON message per line.
//! Clients of 2026-07-28 say their version with each request, those before it shake
//! hands first. Both are served.

use std::{
    io::{BufRead, Write},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};

use serde_json::{Value, json};

const STATELESS: &str = "2026-07-28";
const WITH_HANDSHAKE: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const SERVER: &str = "io.modelcontextprotocol/serverInfo";
/// The tools are the same as long as the program runs.
const GOOD_FOR_MS: u64 = 3_600_000;

/// So long without a request, and the apps are left as they were found.
const RESTS_AFTER: Duration = Duration::from_secs(60);

const NOT_JSON: i64 = -32700;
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
    /// Nothing was asked for a while.
    fn rest(&mut self) {}
}

enum Line {
    Said(Value),
    Broken(String),
    End,
}

#[derive(Default)]
struct State {
    /// Nobody listens any more, so nothing more shall be pressed.
    closed: bool,
    at_work: Option<Value>,
    given_up: Vec<Value>,
}

/// What comes in while a request is at work: other requests, a request given up, the end.
pub struct Door {
    halt: Arc<AtomicBool>,
    state: Mutex<State>,
    send: mpsc::Sender<Line>,
}

impl Door {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Ends the service. The act at work is brought to its end and no other begins.
    pub fn close(&self) {
        self.state().closed = true;
        self.halt.store(true, Ordering::Relaxed);
        let _ = self.send.send(Line::End);
    }

    fn give_up(&self, id: Value) {
        let mut state = self.state();
        if state.at_work.as_ref() == Some(&id) {
            self.halt.store(true, Ordering::Relaxed);
        }
        state.given_up.push(id);
    }

    /// False if it was given up before its turn.
    fn begin(&self, id: &Value) -> bool {
        let mut state = self.state();
        state.at_work = Some(id.clone());
        !forget(&mut state, id)
    }

    /// False if it was given up meanwhile; then nobody waits for the answer.
    fn end(&self, id: &Value) -> bool {
        let mut state = self.state();
        state.at_work = None;
        let given_up = forget(&mut state, id);
        if given_up {
            self.halt.store(state.closed, Ordering::Relaxed);
        }
        !given_up
    }

    fn listen(&self, mut input: impl BufRead) {
        let mut line = Vec::new();
        while input.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
            if !line.trim_ascii().is_empty() {
                let said = match serde_json::from_slice(&line) {
                    Ok(message) => self.hear(message),
                    Err(error) => Some(Line::Broken(error.to_string())),
                };
                if said.is_some_and(|s| self.send.send(s).is_err()) {
                    return;
                }
            }
            line.clear();
        }
        self.close();
    }

    fn hear(&self, mut message: Value) -> Option<Line> {
        if message["method"] == "notifications/cancelled" {
            self.give_up(message["params"]["requestId"].take());
            return None;
        }
        Some(Line::Said(message))
    }
}

fn forget(state: &mut State, id: &Value) -> bool {
    let known = state.given_up.len();
    state.given_up.retain(|gone| gone != id);
    state.given_up.len() < known
}

/// Opens the door. `halt` is set while a call that the client has given up is still at
/// work, and for good once nobody listens.
pub fn door(halt: &Arc<AtomicBool>) -> (Arc<Door>, Requests) {
    let (send, requests) = mpsc::channel();
    let door = Door {
        halt: Arc::clone(halt),
        state: Mutex::default(),
        send,
    };
    (Arc::new(door), Requests(requests))
}

pub struct Requests(mpsc::Receiver<Line>);

/// Serves until the client closes the input or the door is closed.
pub fn serve(
    tools: &mut impl Tools,
    door: &Arc<Door>,
    Requests(requests): Requests,
    input: impl BufRead + Send + 'static,
    mut out: impl Write,
) {
    let listening = Arc::clone(door);
    std::thread::spawn(move || listening.listen(input));
    loop {
        let answer = match requests.recv_timeout(RESTS_AFTER) {
            Ok(Line::Said(Value::Array(all))) => {
                // Some older clients send several at once.
                let answers = all.iter().filter_map(|m| answer_one(tools, door, m));
                let answers: Vec<Value> = answers.collect();
                (!answers.is_empty()).then(|| answers.into())
            }
            Ok(Line::Said(message)) => answer_one(tools, door, &message),
            Ok(Line::Broken(why)) => {
                let mut answer = error(NOT_JSON, &why);
                answer["jsonrpc"] = "2.0".into();
                answer["id"] = Value::Null;
                Some(answer)
            }
            Ok(Line::End) | Err(mpsc::RecvTimeoutError::Disconnected) => return,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                tools.rest();
                None
            }
        };
        if let Some(answer) = answer
            && writeln!(out, "{answer}")
                .and_then(|()| out.flush())
                .is_err()
        {
            return;
        }
    }
}

fn answer_one(tools: &mut impl Tools, door: &Door, message: &Value) -> Option<Value> {
    let id = message.get("id")?;
    let mut answer = door.begin(id).then(|| answer(tools, message));
    answer = answer.filter(|_| door.end(id));
    let mut answer = answer?;
    answer["jsonrpc"] = "2.0".into();
    answer["id"] = id.clone();
    Some(answer)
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
    fn all(input: impl Into<Vec<u8>>) -> Vec<Value> {
        let halt = Arc::default();
        let (door, requests) = door(&halt);
        let mut out = Vec::new();
        serve(
            &mut Echo,
            &door,
            requests,
            Cursor::new(input.into()),
            &mut out,
        );
        let lines = String::from_utf8(out).unwrap();
        lines
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }
    fn answers(requests: &[Value]) -> Vec<Value> {
        all(requests
            .iter()
            .map(|r| format!("{r}\n"))
            .collect::<String>())
    }

    #[test]
    fn what_cannot_be_read_is_answered_and_ends_nothing() {
        let mut input = b"{broken\n\xff\xfe\n\n".to_vec();
        input.extend(b"[{\"id\":1,\"method\":\"ping\"},{\"id\":2,\"method\":\"ping\"}]\n");
        let got = all(input);
        assert_eq!(got[0]["error"]["code"], NOT_JSON);
        assert_eq!(got[1]["error"]["code"], NOT_JSON);
        assert_eq!(got[2].as_array().unwrap().len(), 2);
    }

    #[test]
    fn a_request_given_up_does_not_open_a_closed_door_again() {
        let halt = Arc::default();
        let (door, _requests) = door(&halt);
        let (a, b) = (json!("a"), json!("b"));
        assert!(door.begin(&a));
        door.give_up(a.clone());
        door.close();
        assert!(!door.end(&a));
        assert!(halt.load(Ordering::Relaxed));
        door.give_up(b.clone());
        assert!(!door.begin(&b));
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
