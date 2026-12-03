use crate::error::{DeviceError, Error};
use crate::limits::MAX_MESSAGE_BYTES;
use crate::props::{LightState, SYNC_PROPS};
use serde_json::{json, Value};
use tokio::io::{AsyncBufRead, AsyncBufReadExt};

pub const POWER_DURATION_MS: u32 = 200;
pub const SLIDER_DURATION_MS: u32 = 250;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Sudden,
    Smooth,
}

impl Effect {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sudden => "sudden",
            Self::Smooth => "smooth",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    GetProp {
        props: Vec<String>,
    },
    SetPower {
        on: bool,
        effect: Effect,
        duration_ms: u32,
    },
    SetBright {
        brightness: u8,
        effect: Effect,
        duration_ms: u32,
    },
    SetRgb {
        rgb: u32,
        effect: Effect,
        duration_ms: u32,
    },
    SetHsv {
        hue: u16,
        sat: u8,
        effect: Effect,
        duration_ms: u32,
    },
    SetCt {
        kelvin: u32,
        effect: Effect,
        duration_ms: u32,
    },
    SetName {
        name: String,
    },
    StartCf {
        count: i32,
        action: i32,
        expression: String,
    },
    StopCf,
    CronAdd {
        minutes: u32,
    },
    CronDel,
}

impl Command {
    pub fn sync() -> Self {
        Self::GetProp {
            props: SYNC_PROPS.iter().map(|name| (*name).to_string()).collect(),
        }
    }

    pub fn set_power(on: bool) -> Self {
        Self::SetPower {
            on,
            effect: Effect::Smooth,
            duration_ms: POWER_DURATION_MS,
        }
    }

    pub fn set_bright(brightness: u8) -> Self {
        Self::SetBright {
            brightness: brightness.clamp(1, 100),
            effect: Effect::Smooth,
            duration_ms: SLIDER_DURATION_MS,
        }
    }

    pub fn set_rgb(rgb: u32) -> Self {
        Self::SetRgb {
            rgb: rgb & 0x00ff_ffff,
            effect: Effect::Smooth,
            duration_ms: SLIDER_DURATION_MS,
        }
    }

    pub fn set_hsv(hue: u16, sat: u8) -> Self {
        Self::SetHsv {
            hue: hue % 360,
            sat: sat.min(100),
            effect: Effect::Smooth,
            duration_ms: SLIDER_DURATION_MS,
        }
    }

    pub fn prop_names(&self) -> Option<&[String]> {
        match self {
            Self::GetProp { props } => Some(props),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Incoming {
    Result {
        id: u32,
        result: Result<Vec<Value>, DeviceError>,
    },
    Notification(LightState),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClientMessage {
    pub id: u32,
    pub method: String,
    pub params: Vec<Value>,
}

pub fn encode_command(id: u32, command: &Command) -> String {
    let (method, params) = match command {
        Command::GetProp { props } => (
            "get_prop",
            Value::Array(props.iter().cloned().map(Value::String).collect()),
        ),
        Command::SetPower {
            on,
            effect,
            duration_ms,
        } => (
            "set_power",
            json!([if *on { "on" } else { "off" }, effect.as_str(), duration_ms]),
        ),
        Command::SetBright {
            brightness,
            effect,
            duration_ms,
        } => (
            "set_bright",
            json!([brightness, effect.as_str(), duration_ms]),
        ),
        Command::SetRgb {
            rgb,
            effect,
            duration_ms,
        } => ("set_rgb", json!([rgb, effect.as_str(), duration_ms])),
        Command::SetHsv {
            hue,
            sat,
            effect,
            duration_ms,
        } => ("set_hsv", json!([hue, sat, effect.as_str(), duration_ms])),
        Command::SetCt {
            kelvin,
            effect,
            duration_ms,
        } => ("set_ct_abx", json!([kelvin, effect.as_str(), duration_ms])),
        Command::SetName { name } => ("set_name", json!([name])),
        Command::StartCf {
            count,
            action,
            expression,
        } => ("start_cf", json!([count, action, expression])),
        Command::StopCf => ("stop_cf", json!([])),
        Command::CronAdd { minutes } => ("cron_add", json!([0, minutes])),
        Command::CronDel => ("cron_del", json!([0])),
    };
    format!(
        "{}\r\n",
        json!({"id": id, "method": method, "params": params})
    )
}

pub fn encode_ok(id: u32) -> String {
    format!("{{\"id\":{id},\"result\":[\"ok\"]}}\r\n")
}

pub fn encode_error(id: u32, code: i32, message: &str) -> String {
    format!(
        "{}\r\n",
        json!({"id": id, "error": {"code": code, "message": message}})
    )
}

pub fn encode_result_strings(id: u32, values: &[String]) -> String {
    format!(
        "{}\r\n",
        json!({"id": id, "result": values.iter().map(|v| Value::String(v.clone())).collect::<Vec<_>>()})
    )
}

pub fn encode_notification(state: &LightState) -> String {
    let mut params = serde_json::Map::new();
    if let Some(on) = state.power {
        params.insert("power".into(), json!(if on { "on" } else { "off" }));
    }
    if let Some(bright) = state.bright {
        params.insert("bright".into(), json!(bright.to_string()));
    }
    if let Some(mode) = state.color_mode {
        params.insert("color_mode".into(), json!((mode as u8).to_string()));
    }
    if let Some(ct) = state.ct {
        params.insert("ct".into(), json!(ct.to_string()));
    }
    if let Some(rgb) = state.rgb {
        params.insert("rgb".into(), json!(rgb.to_string()));
    }
    if let Some(hue) = state.hue {
        params.insert("hue".into(), json!(hue.to_string()));
    }
    if let Some(sat) = state.sat {
        params.insert("sat".into(), json!(sat.to_string()));
    }
    if let Some(name) = &state.name {
        params.insert("name".into(), json!(name));
    }
    if let Some(flowing) = state.flowing {
        params.insert("flowing".into(), json!(if flowing { "1" } else { "0" }));
    }
    if let Some(delayoff) = state.delayoff {
        params.insert("delayoff".into(), json!(delayoff.to_string()));
    }
    format!("{}\r\n", json!({"method": "props", "params": params}))
}

pub fn parse_incoming(line: &str) -> Result<Incoming, Error> {
    let value: Value = serde_json::from_str(line.trim())
        .map_err(|err| Error::Parse(format!("invalid JSON: {err}")))?;
    let obj = value
        .as_object()
        .ok_or_else(|| Error::Parse("message is not an object".into()))?;

    if obj.get("method").and_then(Value::as_str) == Some("props") {
        let mut state = LightState::default();
        if let Some(params) = obj.get("params").and_then(Value::as_object) {
            state.apply_map(params);
        }
        return Ok(Incoming::Notification(state));
    }

    let id = obj
        .get("id")
        .and_then(Value::as_u64)
        .ok_or_else(|| Error::Parse("missing id".into()))? as u32;

    if let Some(error) = obj.get("error") {
        let code = error.get("code").and_then(Value::as_i64).unwrap_or(-1) as i32;
        let message = error
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("error")
            .to_string();
        return Ok(Incoming::Result {
            id,
            result: Err(DeviceError { code, message }),
        });
    }

    if let Some(result) = obj.get("result").and_then(Value::as_array) {
        return Ok(Incoming::Result {
            id,
            result: Ok(result.clone()),
        });
    }

    Err(Error::Parse("unrecognized message".into()))
}

pub fn parse_client_message(line: &str) -> Result<ClientMessage, Error> {
    let value: Value = serde_json::from_str(line.trim())
        .map_err(|err| Error::Parse(format!("invalid JSON: {err}")))?;
    let obj = value
        .as_object()
        .ok_or_else(|| Error::Parse("command is not an object".into()))?;
    let id = obj
        .get("id")
        .and_then(Value::as_u64)
        .ok_or_else(|| Error::Parse("missing id".into()))? as u32;
    let method = obj
        .get("method")
        .and_then(Value::as_str)
        .ok_or_else(|| Error::Parse("missing method".into()))?
        .to_string();
    let params = obj
        .get("params")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    Ok(ClientMessage { id, method, params })
}

#[derive(Debug, PartialEq, Eq)]
pub enum LineRead {
    Eof,
    Line(String),
    TooLong,
}

/// Read one LF-terminated message, or stop once `max` bytes have arrived without one.
///
/// The returned line does not include the newline. On [`LineRead::TooLong`] the
/// buffered bytes are discarded with the reader state the caller drops.
pub async fn read_limited_line<R>(reader: &mut R, max: usize) -> std::io::Result<LineRead>
where
    R: AsyncBufRead + Unpin,
{
    let mut line: Vec<u8> = Vec::new();
    loop {
        let available = reader.fill_buf().await?;
        if available.is_empty() {
            if line.is_empty() {
                return Ok(LineRead::Eof);
            }
            return Ok(LineRead::Line(decode_line(&line)));
        }
        if let Some(pos) = available.iter().position(|byte| *byte == b'\n') {
            let end = pos + 1;
            if line.len() + end > max {
                reader.consume(end);
                return Ok(LineRead::TooLong);
            }
            line.extend_from_slice(&available[..end]);
            reader.consume(end);
            return Ok(LineRead::Line(decode_line(&line)));
        }
        if line.len() + available.len() > max {
            return Ok(LineRead::TooLong);
        }
        line.extend_from_slice(available);
        let consumed = available.len();
        reader.consume(consumed);
    }
}

fn decode_line(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes)
        .trim_end_matches(['\r', '\n'])
        .to_string()
}

/// Accumulates socket bytes and emits one parsed message per line.
#[derive(Debug, Default)]
pub struct LineBuffer {
    buf: Vec<u8>,
}

impl LineBuffer {
    pub fn new() -> Self {
        Self { buf: Vec::new() }
    }

    pub fn push(&mut self, data: &[u8]) -> Vec<Result<Incoming, Error>> {
        let mut out = Vec::new();
        let mut rest = data;
        while !rest.is_empty() {
            if let Some(pos) = rest.iter().position(|byte| *byte == b'\n') {
                let end = pos + 1;
                if self.buf.len() + end > MAX_MESSAGE_BYTES {
                    self.buf.clear();
                    out.push(Err(Error::Parse("message too long".into())));
                    rest = &rest[end..];
                    continue;
                }
                self.buf.extend_from_slice(&rest[..end]);
                rest = &rest[end..];
                if let Some(parsed) = finish_line(&mut self.buf) {
                    out.push(parsed);
                }
                continue;
            }
            if self.buf.len() + rest.len() > MAX_MESSAGE_BYTES {
                self.buf.clear();
                out.push(Err(Error::Parse("message too long".into())));
            } else {
                self.buf.extend_from_slice(rest);
            }
            break;
        }
        out
    }
}

fn finish_line(buf: &mut Vec<u8>) -> Option<Result<Incoming, Error>> {
    let line = std::mem::take(buf);
    let text = String::from_utf8_lossy(&line);
    let text = text.trim_end_matches(['\r', '\n']);
    if text.is_empty() {
        None
    } else {
        Some(parse_incoming(text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::AsyncRead;

    #[test]
    fn encodes_spec_examples() {
        let power = encode_command(1, &Command::set_power(true));
        assert!(power.contains("\"method\":\"set_power\""));
        assert!(power.contains("\"on\""));
        assert!(power.ends_with("\r\n"));

        let rgb = encode_command(
            1,
            &Command::SetRgb {
                rgb: 255,
                effect: Effect::Smooth,
                duration_ms: 500,
            },
        );
        let parsed: Value = serde_json::from_str(rgb.trim()).unwrap();
        assert_eq!(parsed["params"][0], 255);
        assert_eq!(parsed["params"][1], "smooth");
        assert_eq!(parsed["params"][2], 500);

        let bright = encode_command(1, &Command::set_bright(50));
        assert!(bright.contains("\"set_bright\""));
    }

    #[test]
    fn parses_results_and_errors() {
        match parse_incoming(r#"{"id":1, "result":["ok"]}"#).unwrap() {
            Incoming::Result { id, result } => {
                assert_eq!(id, 1);
                assert_eq!(result.unwrap()[0], "ok");
            }
            other => panic!("{other:?}"),
        }
        match parse_incoming(r#"{"id":2, "error":{"code":-1, "message":"unsupported method"}}"#)
            .unwrap()
        {
            Incoming::Result { result, .. } => {
                let err = result.unwrap_err();
                assert_eq!(err.code, -1);
                assert!(err.message.contains("unsupported"));
            }
            other => panic!("{other:?}"),
        }
        match parse_incoming(r#"{"id":3, "result":["on","100"]}"#).unwrap() {
            Incoming::Result { result, .. } => {
                let values = result.unwrap();
                assert_eq!(values[0], "on");
                assert_eq!(values[1], "100");
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn parses_notification_with_string_values() {
        match parse_incoming(r#"{"method":"props","params":{"power":"on","bright":"10"}}"#).unwrap()
        {
            Incoming::Notification(state) => {
                assert_eq!(state.power, Some(true));
                assert_eq!(state.bright, Some(10));
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn line_buffer_handles_partial_and_multiple_messages() {
        let mut buffer = LineBuffer::new();
        assert!(buffer.push(br#"{"id":1,"result":["ok"]}"#).is_empty());
        let first = buffer.push(b"\r\n{\"method\":\"props\",\"params\":{\"power\":\"off\"}}\r\n");
        assert_eq!(first.len(), 2);
        assert!(matches!(first[0], Ok(Incoming::Result { .. })));
        assert!(matches!(first[1], Ok(Incoming::Notification(_))));
    }

    #[test]
    fn malformed_json_is_an_error_not_a_panic() {
        assert!(parse_incoming("not json").is_err());
        assert!(parse_incoming("{").is_err());
        let mut buffer = LineBuffer::new();
        let parsed = buffer.push(b"garbage\r\n");
        assert!(parsed[0].is_err());
    }

    #[test]
    fn line_buffer_rejects_an_overlong_message() {
        let mut buffer = LineBuffer::new();
        let chunk = vec![b'A'; MAX_MESSAGE_BYTES + 1];
        let parsed = buffer.push(&chunk);
        assert!(parsed[0].is_err());
        assert!(buffer.buf.is_empty());
        let ok = buffer.push(b"{\"id\":1,\"result\":[\"ok\"]}\r\n");
        assert!(matches!(ok[0], Ok(Incoming::Result { .. })));
    }

    #[tokio::test]
    async fn limited_line_stops_before_reading_a_megabyte() {
        let payload = vec![b'A'; 1024 * 1024];
        let mut source = CountingRead {
            data: &payload,
            pos: 0,
        };
        let mut reader = tokio::io::BufReader::with_capacity(8 * 1024, &mut source);
        let result = read_limited_line(&mut reader, MAX_MESSAGE_BYTES)
            .await
            .unwrap();
        assert!(matches!(result, LineRead::TooLong));
        assert!(source.pos < 64 * 1024, "read {} bytes", source.pos);
        assert!(source.pos < payload.len());
    }

    #[tokio::test]
    async fn limited_line_returns_a_normal_result() {
        let payload = b"{\"id\":1,\"result\":[\"ok\"]}\r\n";
        let mut source = CountingRead {
            data: payload,
            pos: 0,
        };
        let mut reader = tokio::io::BufReader::new(&mut source);
        let result = read_limited_line(&mut reader, MAX_MESSAGE_BYTES)
            .await
            .unwrap();
        let LineRead::Line(text) = result else {
            panic!("expected a line");
        };
        assert!(matches!(
            parse_incoming(&text).unwrap(),
            Incoming::Result { id: 1, .. }
        ));
    }

    struct CountingRead<'a> {
        data: &'a [u8],
        pos: usize,
    }

    impl AsyncRead for CountingRead<'_> {
        fn poll_read(
            self: std::pin::Pin<&mut Self>,
            _cx: &mut std::task::Context<'_>,
            buf: &mut tokio::io::ReadBuf<'_>,
        ) -> std::task::Poll<std::io::Result<()>> {
            let this = self.get_mut();
            if this.pos >= this.data.len() {
                return std::task::Poll::Ready(Ok(()));
            }
            let n = (this.data.len() - this.pos).min(buf.remaining()).min(1024);
            buf.put_slice(&this.data[this.pos..this.pos + n]);
            this.pos += n;
            std::task::Poll::Ready(Ok(()))
        }
    }
}
