use crate::pb::Message;
use anyhow::{bail, Result};
use prost::Message as _;
use tokio::io::{AsyncRead, AsyncReadExt};

const MAX_FRAME: u32 = 1024 * 1024;

/// Length-prefixed frame: u32 big-endian size, then the protobuf message.
pub fn encode(msg: &Message) -> Vec<u8> {
    let body = msg.encode_to_vec();
    let mut out = Vec::with_capacity(4 + body.len());
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    out.extend_from_slice(&body);
    out
}

pub async fn read_frame<R: AsyncRead + Unpin>(r: &mut R) -> Result<Message> {
    let len = r.read_u32().await?;
    if len > MAX_FRAME {
        bail!("frame of {len} bytes exceeds the {MAX_FRAME} byte limit");
    }
    let mut buf = vec![0u8; len as usize];
    r.read_exact(&mut buf).await?;
    Ok(Message::decode(buf.as_slice())?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn frame_round_trip() {
        let msg = Message {
            id: "m-1".into(),
            payload: b"hello".to_vec(),
            sent_at_ms: 42,
        };
        let bytes = encode(&msg);
        let back = read_frame(&mut bytes.as_slice()).await.unwrap();
        assert_eq!(back, msg);
    }

    #[tokio::test]
    async fn oversized_frame_is_rejected() {
        let bytes = (MAX_FRAME + 1).to_be_bytes();
        assert!(read_frame(&mut bytes.as_slice()).await.is_err());
    }
}
