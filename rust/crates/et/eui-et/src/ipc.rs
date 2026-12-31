//! core-host IPC 协议类型与长度前缀分帧（契约 §5，供 `eui-core-host` 服务端与 `RpcFfiClient` 共用）。
//!
//! - 分帧：4 字节大端长度前缀 + UTF-8 JSON 负载。
//! - 信封：请求 `{id, op, params}`；成功 `{id, ok:true, result}`；失败 `{id, ok:false, error:{code,message}}`。

use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::Value;

pub const MAX_FRAME_BYTES: usize = 16 * 1024 * 1024;
pub const WINDOWS_PIPE_NAME: &str = r"\\.\pipe\easytier-eui-core-host";
pub const SOCKET_REL_PATH: &str = "runtime/core-host.sock";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HostOp {
    Start,
    Stop,
    Status,
    Snapshot,
    CheckPeers,
    Shutdown,
}

impl HostOp {
    pub fn as_str(&self) -> &'static str {
        match self {
            HostOp::Start => "start",
            HostOp::Stop => "stop",
            HostOp::Status => "status",
            HostOp::Snapshot => "snapshot",
            HostOp::CheckPeers => "check_peers",
            HostOp::Shutdown => "shutdown",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IpcRequest {
    pub id: String,
    pub op: HostOp,
    #[serde(default)]
    pub params: Value,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IpcErrorBody {
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IpcResponse {
    pub id: String,
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<IpcErrorBody>,
}

impl IpcResponse {
    pub fn success(id: impl Into<String>, result: Value) -> Self {
        Self {
            id: id.into(),
            ok: true,
            result: Some(result),
            error: None,
        }
    }

    pub fn failure(
        id: impl Into<String>,
        code: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            ok: false,
            result: None,
            error: Some(IpcErrorBody {
                code: code.into(),
                message: message.into(),
            }),
        }
    }
}

/// Unix socket 路径（`data/runtime/core-host.sock`）。
pub fn unix_socket_path(data_dir: &Path) -> PathBuf {
    data_dir.join("runtime").join("core-host.sock")
}

pub fn encode_frame<T: Serialize>(value: &T) -> io::Result<Vec<u8>> {
    let payload =
        serde_json::to_vec(value).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    if payload.len() > MAX_FRAME_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "frame exceeds max size",
        ));
    }
    let mut out = Vec::with_capacity(4 + payload.len());
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    out.extend_from_slice(&payload);
    Ok(out)
}

pub fn write_frame<W: Write, T: Serialize>(writer: &mut W, value: &T) -> io::Result<()> {
    let frame = encode_frame(value)?;
    writer.write_all(&frame)?;
    writer.flush()
}

/// 读取一帧原始字节（帧未完成时 EOF 返回 `UnexpectedEof` 错误）。
pub fn read_frame<R: Read>(reader: &mut R) -> io::Result<Vec<u8>> {
    let mut header = [0u8; 4];
    reader.read_exact(&mut header)?;
    read_body(reader, header)
}

/// 读取一帧原始字节；对端在首字节前正常 EOF 返回 `Ok(None)`，帧中途 EOF 返回错误。
pub fn read_frame_opt<R: Read>(reader: &mut R) -> io::Result<Option<Vec<u8>>> {
    let mut header = [0u8; 4];
    let n = reader.read(&mut header[..1])?;
    if n == 0 {
        return Ok(None);
    }
    reader.read_exact(&mut header[1..])?;
    Ok(Some(read_body(reader, header)?))
}

fn read_body<R: Read>(reader: &mut R, header: [u8; 4]) -> io::Result<Vec<u8>> {
    let len = u32::from_be_bytes(header) as usize;
    if len > MAX_FRAME_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "frame exceeds max size",
        ));
    }
    let mut buf = vec![0u8; len];
    reader.read_exact(&mut buf)?;
    Ok(buf)
}

pub fn write_json_frame<W: Write, T: Serialize>(writer: &mut W, value: &T) -> io::Result<()> {
    write_frame(writer, value)
}

pub fn read_json_frame<R: Read, T: DeserializeOwned>(reader: &mut R) -> io::Result<Option<T>> {
    match read_frame_opt(reader)? {
        Some(bytes) => {
            let v = serde_json::from_slice(&bytes)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
            Ok(Some(v))
        }
        None => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn envelope_json_matches_contract() {
        let req = IpcRequest {
            id: "req-1".to_string(),
            op: HostOp::CheckPeers,
            params: serde_json::json!({"uris": ["tcp://192.0.2.1:11010"]}),
        };
        let v: Value = serde_json::to_value(&req).unwrap();
        assert_eq!(v["op"], "check_peers");
        assert_eq!(v["id"], "req-1");

        let ok = IpcResponse::success("req-1", serde_json::json!({"running": true}));
        let ok_json: Value = serde_json::to_value(&ok).unwrap();
        assert_eq!(
            ok_json,
            serde_json::json!({"id":"req-1","ok":true,"result":{"running":true}})
        );
        assert!(ok.error.is_none());
    }

    #[test]
    fn length_prefixed_frames_roundtrip_and_eof() {
        let mut buf = Vec::new();
        write_json_frame(
            &mut buf,
            &IpcRequest {
                id: "1".into(),
                op: HostOp::Status,
                params: Value::Null,
            },
        )
        .unwrap();
        write_json_frame(
            &mut buf,
            &IpcResponse::success("1", serde_json::json!({"ok": 1})),
        )
        .unwrap();
        let mut cur = Cursor::new(buf);
        let r1: IpcRequest = read_json_frame(&mut cur).unwrap().unwrap();
        assert_eq!(r1.op, HostOp::Status);
        let r2: IpcResponse = read_json_frame(&mut cur).unwrap().unwrap();
        assert_eq!(r2.id, "1");
        let end: Option<IpcResponse> = read_json_frame(&mut cur).unwrap();
        assert!(end.is_none());
    }

    #[test]
    fn truncated_or_oversized_frame_rejected() {
        let short_body = vec![0, 0, 0, 10, b'{'];
        assert!(read_frame(&mut Cursor::new(&short_body)).is_err());
        let big = ((MAX_FRAME_BYTES as u32) + 1).to_be_bytes().to_vec();
        assert!(read_frame(&mut Cursor::new(&big)).is_err());
    }
}
