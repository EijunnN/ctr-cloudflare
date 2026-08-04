use std::{
    env,
    fs::{self, OpenOptions},
    io::ErrorKind,
    io::Write,
    net::{SocketAddr, TcpStream, UdpSocket},
    sync::mpsc::Sender,
    thread,
    time::Duration,
};

use serde::Deserialize;
use tungstenite::{Message, client::IntoClientRequest, stream::MaybeTlsStream};

use crate::api::Session;

#[derive(Debug, Clone)]
pub enum NetEvent {
    Connected(Vec<Player>),
    PlayerConnected(Player),
    PlayerDisconnected(u8),
    Desync(u32),
    Error(String),
}

#[derive(Debug, Clone, Deserialize)]
pub struct Player {
    pub slot: u8,
    pub nickname: String,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ServerEvent {
    Welcome { players: Vec<Player> },
    PlayerConnected { slot: u8, nickname: String },
    PlayerDisconnected { slot: u8 },
    Desync { frame: u32 },
    Error { code: String },
}

const PROTOCOL_VERSION: u8 = 1;
const CLIENT_RELAY: u8 = 5;
const SERVER_RELAY: u8 = 6;
const HOST_GAME_PORT: u16 = 31200;
const PROXY_PORT_BASE: u16 = 31201;
const MAX_DATAGRAM_BYTES: usize = 2048;

pub fn connect(base_url: String, session: Session, events: Sender<NetEvent>) {
    thread::spawn(move || {
        if let Err(error) = run(base_url, session, &events) {
            let _ = events.send(NetEvent::Error(error));
        }
    });
}

fn run(base_url: String, session: Session, events: &Sender<NetEvent>) -> Result<(), String> {
    debug_log(session.slot, "iniciando websocket");
    let socket_url = if let Some(rest) = base_url.strip_prefix("https://") {
        format!("wss://{rest}")
    } else if let Some(rest) = base_url.strip_prefix("http://") {
        format!("ws://{rest}")
    } else {
        return Err("URL de servidor inválida".into());
    };
    let url = format!("{socket_url}/v1/rooms/{}/connect", session.room_code);
    let mut request = url
        .into_client_request()
        .map_err(|error| format!("WebSocket inválido: {error}"))?;
    let authorization = format!("Bearer {}", session.token)
        .parse()
        .map_err(|_| "Token inválido".to_string())?;
    request.headers_mut().insert("Authorization", authorization);

    let (mut socket, _) = tungstenite::connect(request)
        .map_err(|error| format!("No se pudo abrir la partida: {error}"))?;
    debug_log(session.slot, "websocket conectado");
    set_nonblocking(socket.get_mut())?;

    // Each process gets a deterministic loopback port. The emulator sees a
    // normal UDP peer while this client carries the datagrams through WSS.
    let proxy_port = PROXY_PORT_BASE + u16::from(session.slot);
    let udp = UdpSocket::bind(("127.0.0.1", proxy_port))
        .map_err(|error| format!("No se pudo iniciar el netcode local: {error}"))?;
    debug_log(
        session.slot,
        &format!("udp enlazado 127.0.0.1:{proxy_port}"),
    );
    udp.set_nonblocking(true)
        .map_err(|error| format!("No se pudo configurar el netcode local: {error}"))?;

    let mut target = if session.slot == 0 {
        Some(SocketAddr::from(([127, 0, 0, 1], HOST_GAME_PORT)))
    } else {
        None
    };
    let mut udp_buffer = [0_u8; MAX_DATAGRAM_BYTES];

    loop {
        for _ in 0..32 {
            match udp.recv_from(&mut udp_buffer) {
                Ok((length, source)) => {
                    debug_log(
                        session.slot,
                        &format!(
                            "udp recibido {length} bytes de {source}: {}",
                            hex_preview(&udp_buffer[..length])
                        ),
                    );
                    if session.slot != 0 {
                        target = Some(source);
                    }
                    debug_log(session.slot, &format!("udp->wss {length} bytes"));
                    match socket.write(Message::Binary(encode_relay(&udp_buffer[..length]).into()))
                    {
                        Ok(()) => {}
                        Err(tungstenite::Error::Io(error))
                            if error.kind() == ErrorKind::WouldBlock => {}
                        Err(error) => {
                            return Err(format!("No se pudo enviar netcode: {error}"));
                        }
                    }
                }
                Err(error)
                    if matches!(
                        error.kind(),
                        ErrorKind::WouldBlock | ErrorKind::ConnectionReset
                    ) =>
                {
                    break;
                }
                Err(error) => return Err(format!("El netcode UDP falló: {error}")),
            }
        }

        match socket.flush() {
            Ok(()) => {}
            Err(tungstenite::Error::Io(error)) if error.kind() == ErrorKind::WouldBlock => {}
            Err(error) => return Err(format!("No se pudo vaciar el netcode: {error}")),
        }

        match socket.read() {
            Ok(Message::Text(text)) => handle_text(text.as_str(), events)?,
            Ok(Message::Binary(packet)) => {
                if let Some((_source_slot, datagram)) = decode_server_relay(packet.as_ref()) {
                    if let Some(destination) = target {
                        debug_log(
                            session.slot,
                            &format!(
                                "wss->udp {} bytes a {destination}: {}",
                                datagram.len(),
                                hex_preview(datagram)
                            ),
                        );
                        udp.send_to(datagram, destination).map_err(|error| {
                            format!("No se pudo entregar netcode al juego: {error}")
                        })?;
                    }
                }
            }
            Ok(Message::Close(_)) => {
                return Err("La sala cerró la conexión".into());
            }
            Ok(_) => {}
            Err(tungstenite::Error::Io(error))
                if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
            {
                thread::sleep(Duration::from_millis(1));
            }
            Err(error) => {
                return Err(format!("Conexión perdida: {error}"));
            }
        }
    }
}

fn set_nonblocking(stream: &mut MaybeTlsStream<TcpStream>) -> Result<(), String> {
    match stream {
        MaybeTlsStream::Plain(stream) => stream.set_nonblocking(true),
        MaybeTlsStream::Rustls(stream) => stream.sock.set_nonblocking(true),
        _ => return Err("Transporte TLS no compatible".into()),
    }
    .map_err(|error| format!("No se pudo configurar WebSocket: {error}"))
}

fn debug_log(slot: u8, message: &str) {
    let Some(directory) = env::var_os("CTR_NET_LOG") else {
        return;
    };
    let directory = std::path::PathBuf::from(directory);
    let _ = fs::create_dir_all(&directory);
    let path = directory.join(format!("net-slot{slot}-{}.log", std::process::id()));
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{message}");
    }
}

fn hex_preview(bytes: &[u8]) -> String {
    bytes
        .iter()
        .take(64)
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn encode_relay(datagram: &[u8]) -> Vec<u8> {
    let mut packet = Vec::with_capacity(datagram.len() + 2);
    packet.extend_from_slice(&[PROTOCOL_VERSION, CLIENT_RELAY]);
    packet.extend_from_slice(datagram);
    packet
}

fn decode_server_relay(packet: &[u8]) -> Option<(u8, &[u8])> {
    if packet.len() < 4 || packet[0] != PROTOCOL_VERSION || packet[1] != SERVER_RELAY {
        return None;
    }
    Some((packet[2], &packet[3..]))
}

fn handle_text(text: &str, events: &Sender<NetEvent>) -> Result<(), String> {
    let message: ServerEvent =
        serde_json::from_str(text).map_err(|error| format!("Mensaje inválido: {error}"))?;
    let event = match message {
        ServerEvent::Welcome { players } => NetEvent::Connected(players),
        ServerEvent::PlayerConnected { slot, nickname } => {
            NetEvent::PlayerConnected(Player { slot, nickname })
        }
        ServerEvent::PlayerDisconnected { slot } => NetEvent::PlayerDisconnected(slot),
        ServerEvent::Desync { frame } => NetEvent::Desync(frame),
        ServerEvent::Error { code } => NetEvent::Error(code),
    };
    events.send(event).map_err(|_| "Interfaz cerrada".into())
}

#[cfg(test)]
mod tests {
    use super::{decode_server_relay, encode_relay};

    #[test]
    fn relay_packets_preserve_enet_datagrams() {
        assert_eq!(encode_relay(&[0xde, 0xad]), [1, 5, 0xde, 0xad]);
        assert_eq!(
            decode_server_relay(&[1, 6, 1, 0xbe, 0xef]),
            Some((1, &[0xbe, 0xef][..]))
        );
    }

    #[test]
    fn relay_packets_reject_wrong_protocol() {
        assert_eq!(decode_server_relay(&[2, 6, 0, 1]), None);
    }
}
