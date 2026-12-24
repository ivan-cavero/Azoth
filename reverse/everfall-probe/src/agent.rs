//! The small JSON bridge to each probe's JavaScript agent.
//!
//! The frida crate's synchronous `exports.call` waits without a timeout, so this
//! module posts requests itself, receives replies through a script message
//! handler, and waits with a deadline.

use std::collections::{HashMap, VecDeque};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

use frida::{Message, ScriptHandler};
use serde_json::{Value, json};

use crate::error::{Error, Result};

#[derive(Debug, Clone, PartialEq)]
enum Reply {
    Ok(Value),
    Err(String),
}

/// One parsed reply or event from a probe script.
#[derive(Debug, Clone, PartialEq)]
enum Incoming {
    Reply { id: u64, reply: Reply },
    Event(Value),
    ScriptError(String),
}

/// Parse one Frida message frame sent by a probe (`send()` or a script error).
fn parse_frame(raw: &str) -> Option<Incoming> {
    let frame: Value = serde_json::from_str(raw).ok()?;
    match frame.get("type").and_then(Value::as_str)? {
        "send" => {
            let payload = frame.get("payload")?;
            if let Some(id) = payload.get("probe_reply").and_then(Value::as_u64) {
                let ok = payload.get("ok").and_then(Value::as_bool).unwrap_or(false);
                let reply = if ok {
                    Reply::Ok(payload.get("value").cloned().unwrap_or(Value::Null))
                } else {
                    Reply::Err(
                        payload
                            .get("error")
                            .and_then(Value::as_str)
                            .unwrap_or("javascript error")
                            .to_owned(),
                    )
                };
                Some(Incoming::Reply { id, reply })
            } else {
                Some(Incoming::Event(payload.clone()))
            }
        }
        "error" => Some(Incoming::ScriptError(
            frame
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or("script error")
                .to_owned(),
        )),
        _ => None,
    }
}

/// The zero-sized handler given to frida's script message callback.
///
/// frida 0.17's callback passes its channel pointer where a handler reference
/// is expected; a zero-sized type has no fields to read through it.
#[derive(Debug)]
pub(crate) struct QueueHandler;

impl ScriptHandler for QueueHandler {
    fn on_message(&mut self, message: Message, _data: Option<Vec<u8>>) {
        let incoming = match message {
            Message::Other(value) => value
                .get("data")
                .and_then(Value::as_str)
                .and_then(parse_frame),
            Message::Error(error) => Some(Incoming::ScriptError(error.description)),
            Message::Log(log) => {
                println!("[script] {}", log.payload);
                None
            }
            Message::Send(_) => None,
        };
        if let Some(incoming) = incoming {
            push(incoming);
        }
    }
}

#[derive(Debug, Default)]
struct Channel {
    replies: HashMap<u64, Reply>,
    events: VecDeque<Value>,
}

fn shared() -> &'static (Mutex<Channel>, Condvar) {
    static SHARED: OnceLock<(Mutex<Channel>, Condvar)> = OnceLock::new();
    SHARED.get_or_init(|| (Mutex::new(Channel::default()), Condvar::new()))
}

fn push(incoming: Incoming) {
    let (lock, condvar) = shared();
    let mut channel = lock.lock().expect("agent channel lock poisoned");
    match incoming {
        Incoming::Reply { id, reply } => {
            channel.replies.insert(id, reply);
            condvar.notify_all();
        }
        Incoming::Event(event) => channel.events.push_back(event),
        Incoming::ScriptError(text) => channel
            .events
            .push_back(json!({ "probe_script_error": text })),
    }
}

/// Wait for the reply to request `id`, or fail after `timeout`.
pub(crate) fn wait_reply(id: u64, timeout: Duration) -> Result<Value> {
    let deadline = Instant::now() + timeout;
    let (lock, condvar) = shared();
    let mut channel = lock.lock().expect("agent channel lock poisoned");
    loop {
        if let Some(reply) = channel.replies.remove(&id) {
            return match reply {
                Reply::Ok(value) => Ok(value),
                Reply::Err(message) => Err(Error::new(message)),
            };
        }
        let now = Instant::now();
        if now >= deadline {
            return Err(Error::new(format!(
                "no answer in {} s",
                format_seconds(timeout)
            )));
        }
        let (next, _) = condvar
            .wait_timeout(channel, deadline - now)
            .expect("agent channel lock poisoned");
        channel = next;
    }
}

/// Take every queued event from the script.
pub(crate) fn take_events() -> Vec<Value> {
    let (lock, _) = shared();
    let mut channel = lock.lock().expect("agent channel lock poisoned");
    channel.events.drain(..).collect()
}

fn format_seconds(timeout: Duration) -> String {
    let seconds = timeout.as_secs_f64();
    if seconds.fract().abs() < f64::EPSILON {
        format!("{}", seconds as u64)
    } else {
        format!("{seconds}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_replies_events_and_errors() {
        let ok =
            parse_frame(r#"{"type":"send","payload":{"probe_reply":3,"ok":true,"value":{"n":7}}}"#)
                .expect("reply parses");
        assert_eq!(
            ok,
            Incoming::Reply {
                id: 3,
                reply: Reply::Ok(json!({"n": 7}))
            }
        );
        let err = parse_frame(
            r#"{"type":"send","payload":{"probe_reply":4,"ok":false,"error":"bad bytes"}}"#,
        )
        .expect("error reply parses");
        assert_eq!(
            err,
            Incoming::Reply {
                id: 4,
                reply: Reply::Err("bad bytes".to_owned())
            }
        );
        let event =
            parse_frame(r#"{"type":"send","payload":{"ev":"ready","n":1}}"#).expect("event parses");
        assert_eq!(event, Incoming::Event(json!({"ev": "ready", "n": 1})));
        let script_error =
            parse_frame(r#"{"type":"error","description":"boom"}"#).expect("error parses");
        assert_eq!(script_error, Incoming::ScriptError("boom".to_owned()));
        assert!(parse_frame("not json").is_none());
        assert!(parse_frame(r#"{"type":"log","payload":"hi"}"#).is_none());
    }

    #[test]
    fn formats_the_timeout_like_python() {
        assert_eq!(format_seconds(Duration::from_secs(10)), "10");
        assert_eq!(format_seconds(Duration::from_millis(2500)), "2.5");
    }
}
