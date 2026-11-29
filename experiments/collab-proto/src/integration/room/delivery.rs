//! One cursor and one complete delta per loopback connection. Request and
//! response credentials belong to a pair of enrolled devices in one epoch.
use super::*;
use std::{
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    time::Duration,
};

const KEY_BYTES: usize = 32;
pub const FRAME_OVERHEAD: usize = KEY_BYTES + 4;
const MAX_PAYLOAD: usize = 16 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(5);

pub struct Listener(TcpListener);

impl Listener {
    pub fn bind() -> io::Result<Self> {
        Ok(Self(TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?))
    }
    pub fn port(&self) -> io::Result<u16> {
        Ok(self.0.local_addr()?.port())
    }
    pub fn accept(&self) -> io::Result<TcpStream> {
        let (stream, _) = self.0.accept()?;
        setup(stream)
    }
}

fn setup(stream: TcpStream) -> io::Result<TcpStream> {
    stream.set_read_timeout(Some(TIMEOUT))?;
    stream.set_write_timeout(Some(TIMEOUT))?;
    stream.set_nodelay(true)?;
    Ok(stream)
}

pub fn connect(port: u16) -> io::Result<TcpStream> {
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    setup(TcpStream::connect_timeout(&address, TIMEOUT)?)
}

/// Private route configuration, provisioned out-of-band at both endpoints.
/// Separate directional bearer secrets never enter the CRDT or an agent call.
#[derive(Serialize, Deserialize)]
pub struct Route {
    source: Context,
    target: Context,
    request_key: [u8; KEY_BYTES],
    response_key: [u8; KEY_BYTES],
}

fn key() -> io::Result<[u8; KEY_BYTES]> {
    let mut key = [0u8; KEY_BYTES];
    getrandom::fill(&mut key).map_err(|e| io::Error::other(e.to_string()))?;
    Ok(key)
}

fn encode(key: &[u8; KEY_BYTES], payload: &[u8]) -> io::Result<Vec<u8>> {
    if payload.len() > MAX_PAYLOAD {
        return Err(invalid("room transport frame exceeds 16 MiB"));
    }
    let mut frame = Vec::with_capacity(FRAME_OVERHEAD + payload.len());
    frame.extend((payload.len() as u32).to_be_bytes());
    frame.extend(key);
    frame.extend(payload);
    Ok(frame)
}

fn read(reader: &mut impl Read, key: &[u8; KEY_BYTES]) -> io::Result<Vec<u8>> {
    let mut length = [0; 4];
    reader.read_exact(&mut length)?;
    let length = u32::from_be_bytes(length) as usize;
    if length > MAX_PAYLOAD {
        return Err(invalid("room transport frame exceeds 16 MiB"));
    }
    let mut provided = [0; KEY_BYTES];
    reader.read_exact(&mut provided)?;
    if provided != *key {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "incorrect route credential",
        ));
    }
    let mut payload = vec![0; length];
    reader.read_exact(&mut payload)?;
    Ok(payload)
}

impl Route {
    pub fn target_device(&self) -> Device {
        self.target.writer.device
    }

    pub fn issue(source: &Peer, target: &Peer) -> io::Result<Self> {
        let (source, target) = (source.context(), target.context());
        if source.room != target.room
            || source.epoch != target.epoch
            || source.writer == target.writer
        {
            return Err(invalid(
                "a route requires two distinct endpoints of the same room epoch",
            ));
        }
        Ok(Self {
            source,
            target,
            request_key: key()?,
            response_key: key()?,
        })
    }

    pub fn request(&self, target: &Peer) -> io::Result<Vec<u8>> {
        if target.context() != self.target {
            return Err(invalid(
                "route belongs to a different receiving device or epoch",
            ));
        }
        encode(&self.request_key, &target.cursor()?)
    }

    pub fn response(&self, source: &Peer, reader: &mut impl Read) -> io::Result<Vec<u8>> {
        if source.context() != self.source {
            return Err(invalid(
                "route belongs to a different sending device or epoch",
            ));
        }
        let cursor = read(reader, &self.request_key)?;
        encode(
            &self.response_key,
            &source.delta_from(&cursor, Some(self.target))?,
        )
    }

    pub fn deliver(
        &self,
        target: &mut Peer,
        reader: &mut impl Read,
    ) -> io::Result<(usize, Vec<Notice>)> {
        if target.context() != self.target {
            return Err(invalid(
                "route belongs to a different receiving device or epoch",
            ));
        }
        let packet = read(reader, &self.response_key)?;
        let notices = target.receive_from(&packet, Some(self.source))?;
        Ok((FRAME_OVERHEAD + packet.len(), notices))
    }

    pub fn serve_once(&self, source: &Peer, listener: &Listener) -> io::Result<()> {
        let mut stream = listener.accept()?;
        let response = self.response(source, &mut stream)?;
        stream.write_all(&response)
    }

    /// Reconnect using the receiver's current cursor even after a short prior
    /// request/reply. Counts include protocol headers and exclude TCP/IP.
    pub fn pull(&self, target: &mut Peer, port: u16) -> io::Result<Transfer> {
        let mut stream = connect(port)?;
        let request = self.request(target)?;
        stream.write_all(&request)?;
        let (received, notices) = self.deliver(target, &mut stream)?;
        Ok(Transfer {
            sent: request.len(),
            received,
            notices,
        })
    }
}

#[derive(Serialize)]
pub struct Transfer {
    pub sent: usize,
    pub received: usize,
    pub notices: Vec<Notice>,
}
