use std::io;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};

use vimp_proto::Pose;

use crate::config::resolve_endpoint;
use crate::runtime::{ClientRuntime, RuntimeConfig, RuntimeEvent};

pub const MAX_DATAGRAM: usize = 65_535;
pub const RECEIVE_BATCH: usize = 128;

fn transient(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::WouldBlock
            | io::ErrorKind::Interrupted
            | io::ErrorKind::ConnectionReset
            | io::ErrorKind::ConnectionRefused
    )
}

pub struct UdpTransport {
    socket: UdpSocket,
    peer: SocketAddr,
}

impl UdpTransport {
    pub fn open(server: &str) -> io::Result<Self> {
        let peer = resolve_endpoint(server).map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e.to_string()))?;
        UdpTransport::to_peer(peer)
    }

    pub fn to_peer(peer: SocketAddr) -> io::Result<Self> {
        let bind = match peer {
            SocketAddr::V4(_) => SocketAddr::from((Ipv4Addr::UNSPECIFIED, 0)),
            SocketAddr::V6(_) => SocketAddr::from((Ipv6Addr::UNSPECIFIED, 0)),
        };
        let socket = UdpSocket::bind(bind)?;
        socket.set_nonblocking(true)?;
        Ok(UdpTransport { socket, peer })
    }

    pub fn peer(&self) -> SocketAddr {
        self.peer
    }

    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.socket.local_addr()
    }

    pub fn send(&self, datagrams: &[Vec<u8>]) -> io::Result<usize> {
        let mut sent = 0;
        for datagram in datagrams {
            match self.socket.send_to(datagram, self.peer) {
                Ok(n) if n == datagram.len() => sent += 1,
                Ok(_) => {
                    return Err(io::Error::new(io::ErrorKind::WriteZero, "the datagram went out cut short"));
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
                Err(e) => return Err(e),
            }
        }
        Ok(sent)
    }

    pub fn receive_into(&self, out: &mut Vec<Vec<u8>>) -> io::Result<usize> {
        let mut buf = [0u8; MAX_DATAGRAM];
        let mut got = 0;
        while got < RECEIVE_BATCH {
            match self.socket.recv_from(&mut buf) {
                Ok((n, from)) => {
                    if from == self.peer {
                        out.push(buf[..n].to_vec());
                        got += 1;
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(e) if transient(&e) => break,
                Err(e) => return Err(e),
            }
        }
        Ok(got)
    }

    pub fn receive(&self) -> io::Result<Vec<Vec<u8>>> {
        let mut out = Vec::new();
        self.receive_into(&mut out)?;
        Ok(out)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LinkStats {
    pub datagrams_sent: u64,
    pub datagrams_received: u64,
    pub rejected: u64,
    pub bytes_sent: u64,
    pub bytes_received: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkStep {
    pub received: usize,
    pub rejected: usize,
    pub sent: usize,
    pub events: Vec<RuntimeEvent>,
}

pub struct ClientLink {
    transport: Option<UdpTransport>,
    runtime: ClientRuntime,
    pub stats: LinkStats,
}

impl ClientLink {
    pub fn offline(config: RuntimeConfig) -> Self {
        ClientLink {
            transport: None,
            runtime: ClientRuntime::new(config),
            stats: LinkStats::default(),
        }
    }

    pub fn open(server: &str, config: RuntimeConfig) -> io::Result<Self> {
        let transport = UdpTransport::open(server)?;
        Ok(ClientLink {
            transport: Some(transport),
            runtime: ClientRuntime::new(config),
            stats: LinkStats::default(),
        })
    }

    pub fn is_linked(&self) -> bool {
        self.transport.is_some()
    }

    pub fn peer(&self) -> Option<SocketAddr> {
        self.transport.as_ref().map(UdpTransport::peer)
    }

    pub fn local_addr(&self) -> Option<io::Result<SocketAddr>> {
        self.transport.as_ref().map(UdpTransport::local_addr)
    }

    pub fn runtime(&self) -> &ClientRuntime {
        &self.runtime
    }

    pub fn runtime_mut(&mut self) -> &mut ClientRuntime {
        &mut self.runtime
    }

    pub fn poll(&mut self, now: u64, local_pose: Option<&Pose>) -> io::Result<LinkStep> {
        let mut incoming = Vec::new();
        if let Some(transport) = &self.transport {
            transport.receive_into(&mut incoming)?;
        }
        let mut received = 0usize;
        let mut rejected = 0usize;
        let mut bytes_received = 0u64;
        for datagram in incoming {
            bytes_received += datagram.len() as u64;
            if self.runtime.on_datagram(&datagram, now) {
                received += 1;
            } else {
                rejected += 1;
            }
        }
        self.stats.datagrams_received += received as u64;
        self.stats.rejected += rejected as u64;
        self.stats.bytes_received += bytes_received;
        let out = self.runtime.tick(now, local_pose);
        let mut sent = 0usize;
        if let Some(transport) = &self.transport {
            sent = transport.send(&out)?;
            self.stats.datagrams_sent += sent as u64;
            self.stats.bytes_sent += out.iter().take(sent).map(|d| d.len() as u64).sum::<u64>();
        }
        let events = self.runtime.take_events();
        Ok(LinkStep { received, rejected, sent, events })
    }

    pub fn bye(&mut self) -> usize {
        let out = self.runtime.bye();
        if out.is_empty() {
            return 0;
        }
        match &self.transport {
            Some(transport) => transport.send(&[out]).unwrap_or(0),
            None => 0,
        }
    }
}
