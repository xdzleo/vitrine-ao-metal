/// O canal com o `xgameruntime.dll`: socket Unix no Linux/macOS; no Windows, TCP em
/// 127.0.0.1 com a chave de 64 caracteres na frente (a mesma ponte TCP do Nexus).
#[cfg(unix)]
pub type Socket = tokio::net::UnixStream;
#[cfg(windows)]
pub type Socket = tokio::net::TcpStream;

pub mod proto;
pub mod router;
pub mod xml;

pub fn encode_message(magic: u32, msg_type: u16, message_buffer: Vec<u8>) -> Vec<u8> {
    let mut buffer = Vec::with_capacity(8);
    let size = message_buffer.len() as u16;
    buffer.extend(magic.to_le_bytes());
    buffer.extend(msg_type.to_le_bytes());
    buffer.extend(size.to_le_bytes());
    buffer.extend(message_buffer);

    buffer
}
