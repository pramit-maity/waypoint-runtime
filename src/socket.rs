//! Host-owned WebSocket connections. A renderer can refer only to its own IDs.
use crate::network;
use serde::{Deserialize, Serialize};
use std::{
    cell::RefCell,
    collections::HashMap,
    io::{ErrorKind, Read, Write},
    net::{TcpStream, ToSocketAddrs},
    rc::Rc,
    sync::Arc,
    time::Duration,
};
use tungstenite::{
    Message, WebSocket,
    client::{IntoClientRequest, client_with_config},
    protocol::{CloseFrame, WebSocketConfig},
};
use url::Url;
use waypoint_js::MAX_SOURCE;

#[derive(Debug, Serialize, Deserialize)]
pub enum Command {
    Open(String, Vec<String>),
    Text(String),
    Bytes(#[serde(with = "network::bytes")] Vec<u8>),
    Read,
    Close(u16, String),
}
#[derive(Debug, Serialize, Deserialize)]
pub enum ResultFrame {
    Open(String),
    Text(String),
    Bytes(#[serde(with = "network::bytes")] Vec<u8>),
    Closed(u16, String),
    None,
}
pub type Exchange = Rc<dyn Fn(u32, Command) -> Result<ResultFrame, String>>;
trait Io: Read + Write {}
impl<T: Read + Write> Io for T {}
type Connection = WebSocket<Box<dyn Io>>;
pub struct Sockets {
    origin: Url,
    channels: RefCell<HashMap<u32, Connection>>,
}
impl Sockets {
    pub fn new(origin: Url) -> Self {
        Self {
            origin,
            channels: RefCell::default(),
        }
    }
    pub fn transport(self) -> Exchange {
        Rc::new(move |id, cmd| self.call(id, cmd))
    }
    fn connect(&self, raw: &str, protocols: &[String]) -> Result<(Connection, String), String> {
        let mut url = Url::parse(raw).map_err(|_| "Invalid socket URL")?;
        let tls = match url.scheme() {
            "ws" => false,
            "wss" => true,
            _ => return Err("Expected ws or wss".into()),
        };
        if url.fragment().is_some() || self.origin.scheme() == "https" && !tls {
            return Err("Invalid or insecure socket URL".into());
        }
        url.set_scheme(if tls { "https" } else { "http" })
            .map_err(|_| "URL scheme")?;
        network::validate(&self.origin, &url)?;
        if protocols.len() > 32
            || protocols
                .iter()
                .any(|s| s.len() > 128 || crate::fetch::header_name(s).is_err())
        {
            return Err("Invalid protocol list".into());
        }
        let host = url
            .host_str()
            .ok_or("Missing host")?
            .trim_matches(['[', ']']);
        let port = url.port_or_known_default().ok_or("Missing port")?;
        let addrs = (host, port).to_socket_addrs().map_err(|_| "DNS failed")?;
        let stream = addrs
            .filter(|a| {
                network::public(a.ip()) || (network::loopback(&url) && a.ip().is_loopback())
            })
            .take(4)
            .find_map(|a| TcpStream::connect_timeout(&a, Duration::from_secs(3)).ok())
            .ok_or("Socket connection failed")?;
        stream
            .set_read_timeout(Some(Duration::from_secs(6)))
            .map_err(|_| "Socket timeout")?;
        stream
            .set_write_timeout(Some(Duration::from_secs(6)))
            .map_err(|_| "Socket timeout")?;
        let ctl = stream.try_clone().map_err(|_| "Socket handle")?;
        let io: Box<dyn Io> = if tls {
            let mut roots = rustls::RootCertStore::empty();
            roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
            let config = rustls::ClientConfig::builder_with_provider(Arc::new(
                rustls_rustcrypto::provider(),
            ))
            .with_safe_default_protocol_versions()
            .map_err(|_| "TLS versions")?
            .with_root_certificates(roots)
            .with_no_client_auth();
            let name =
                rustls::pki_types::ServerName::try_from(host.to_owned()).map_err(|_| "TLS name")?;
            let conn =
                rustls::ClientConnection::new(Arc::new(config), name).map_err(|_| "TLS setup")?;
            Box::new(rustls::StreamOwned::new(conn, stream))
        } else {
            Box::new(stream)
        };
        let mut req = raw
            .into_client_request()
            .map_err(|_| "Invalid socket request")?;
        req.headers_mut().insert(
            "origin",
            self.origin
                .origin()
                .ascii_serialization()
                .parse()
                .map_err(|_| "Invalid origin")?,
        );
        if !protocols.is_empty() {
            req.headers_mut().insert(
                "sec-websocket-protocol",
                protocols.join(", ").parse().map_err(|_| "Protocol list")?,
            );
        }
        let cfg = WebSocketConfig::default()
            .read_buffer_size(16384)
            .write_buffer_size(0)
            .max_message_size(Some(MAX_SOURCE))
            .max_frame_size(Some(MAX_SOURCE));
        let (ws, response) =
            client_with_config(req, io, Some(cfg)).map_err(|_| "WebSocket handshake failed")?;
        ctl.set_read_timeout(Some(Duration::from_millis(15)))
            .map_err(|_| "Socket timeout")?;
        let protocol = response
            .headers()
            .get("sec-websocket-protocol")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        Ok((ws, protocol.into()))
    }
    pub fn call(&self, id: u32, cmd: Command) -> Result<ResultFrame, String> {
        let mut all = self.channels.borrow_mut();
        if let Command::Open(url, protocols) = cmd {
            if all.len() >= 8 || all.contains_key(&id) {
                return Err("Socket limit".into());
            }
            let (ws, protocol) = self.connect(&url, &protocols)?;
            all.insert(id, ws);
            return Ok(ResultFrame::Open(protocol));
        }
        let ws = all.get_mut(&id).ok_or("Socket closed")?;
        let r = match cmd {
            Command::Text(s) if s.len() <= MAX_SOURCE => {
                ws.send(Message::Text(s.into())).map(|_| ResultFrame::None)
            }
            Command::Bytes(bytes) if bytes.len() <= MAX_SOURCE => ws
                .send(Message::Binary(bytes.into()))
                .map(|_| ResultFrame::None),
            Command::Read => match ws.read() {
                Ok(Message::Text(v)) => Ok(ResultFrame::Text(v.to_string())),
                Ok(Message::Binary(v)) => Ok(ResultFrame::Bytes(v.to_vec())),
                Ok(Message::Close(frame)) => {
                    let _ = ws.flush();
                    let (code, reason) = frame
                        .map(|f| (u16::from(f.code), f.reason.to_string()))
                        .unwrap_or((1005, String::new()));
                    Ok(ResultFrame::Closed(code, reason))
                }
                Ok(_) => {
                    let _ = ws.flush();
                    Ok(ResultFrame::None)
                }
                Err(tungstenite::Error::Io(e))
                    if matches!(e.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock) =>
                {
                    Ok(ResultFrame::None)
                }
                Err(e) => Err(e),
            },
            Command::Close(code, reason)
                if (code == 1000 || (3000..5000).contains(&code)) && reason.len() <= 123 =>
            {
                ws.close(Some(CloseFrame {
                    code: code.into(),
                    reason: reason.into(),
                }))
                .map(|_| ResultFrame::None)
            }
            _ => return Err("Invalid message".into()),
        };
        if matches!(r, Err(_) | Ok(ResultFrame::Closed(..))) {
            all.remove(&id);
        }
        r.map_err(|_| "WebSocket I/O failed".into())
    }
}
