use crate::net::{
    ConnectionAndCodec, NetworkState, NetworkWorker, PacketSender, configuration, handshake, login,
    status,
};
use slab::Slab;

pub trait Handler {
    fn handle(&mut self, packet: &[u8]) -> core::result::Result<(), mser::Error>;
    fn can_read(&self) -> bool;
}

impl Handler for handshake::Handler<'_> {
    fn handle(&mut self, packet: &[u8]) -> core::result::Result<(), mser::Error> {
        <Self as haya_protocol::serverbound::HandshakeHandler>::handle(
            self,
            mser::Reader::new(packet),
        )
    }

    fn can_read(&self) -> bool {
        matches!(*self.state, NetworkState::Handshake)
    }
}

impl Handler for status::Handler<'_, '_> {
    fn handle(&mut self, packet: &[u8]) -> core::result::Result<(), mser::Error> {
        <Self as haya_protocol::serverbound::StatusHandler>::handle(self, mser::Reader::new(packet))
    }

    fn can_read(&self) -> bool {
        true
    }
}

impl Handler for login::Handler<'_> {
    fn handle(&mut self, packet: &[u8]) -> core::result::Result<(), mser::Error> {
        <Self as haya_protocol::serverbound::LoginHandler>::handle(self, mser::Reader::new(packet))
    }

    fn can_read(&self) -> bool {
        matches!(self.conn.state, NetworkState::Login(..))
    }
}

impl Handler for configuration::Handler<'_> {
    fn handle(&mut self, packet: &[u8]) -> core::result::Result<(), mser::Error> {
        <Self as haya_protocol::serverbound::ConfigurationHandler>::handle(
            self,
            mser::Reader::new(packet),
        )
    }

    fn can_read(&self) -> bool {
        matches!(self.conn.state, NetworkState::Configuration)
    }
}

pub fn handle_packets(
    nw: &mut NetworkWorker,
    connections: &mut Slab<ConnectionAndCodec>,
    user_data: u64,
    bid: u16,
    len: u32,
) {
    let c = match connections.get_mut(user_data as usize) {
        Some(x) => x,
        None => unsafe {
            nw.buf.add(bid);
            return;
        },
    };
    c.queue -= 1;
    c.rc -= 1;
    let conn = &mut c.conn;
    let mut s = unsafe { nw.buf.get(bid as usize, len as usize) };
    loop {
        let prev = conn.state;
        let w = PacketSender {
            w: &mut c.send,
            c: &mut nw.compressor,
        };
        match conn.state {
            NetworkState::Handshake => {
                let h = handshake::Handler {
                    state: &mut conn.state,
                    allow_transfer: nw.c.allow_transfer,
                };
                match c.recv.read(s, &mut nw.decompressor, h) {
                    Ok(_) => {}
                    Err(_) => {
                        debug!("protocol error");
                        conn.state = NetworkState::Disconnect;
                    }
                };
            }
            NetworkState::Status => {
                let h = status::Handler {
                    w,
                    status: &nw.status,
                };
                match c.recv.read(s, &mut nw.decompressor, h) {
                    Ok(_) => {}
                    Err(_) => {
                        debug!("protocol error");
                        conn.state = NetworkState::Disconnect;
                    }
                };
            }
            NetworkState::Login(..) => {
                let mut secret_key = None;
                let mut enable_compress = false;
                let h = login::Handler {
                    conn,
                    w,
                    rng: &mut nw.rng,
                    der: &nw.der,
                    key: &nw.key,
                    secret_key: &mut secret_key,
                    enable_compress: &mut enable_compress,
                    http: &nw.http,
                    online_mode: nw.c.online_mode,
                    fd: nw.fd,
                    ext: &mut nw.ext,
                    user_data,
                    threshold: nw.c.network_compression_threshold,
                    prevent_proxy_connections: nw.c.prevent_proxy_connections,
                };
                match c.recv.read(s, &mut nw.decompressor, h) {
                    Ok(_) => {}
                    Err(_) => {
                        debug!("protocol error");
                        conn.state = NetworkState::Disconnect;
                    }
                };
                if let Some(k) = secret_key {
                    c.recv.enable_encryption(k);
                }
                if enable_compress {
                    c.recv.enable_compress();
                }
            }
            NetworkState::Configuration => {
                let h = configuration::Handler { w, conn };
                match c.recv.read(s, &mut nw.decompressor, h) {
                    Ok(_) => {}
                    Err(_) => {
                        debug!("protocol error");
                        conn.state = NetworkState::Disconnect;
                    }
                };
            }
            NetworkState::Play => {
                break;
            }
            NetworkState::Disconnect => {
                break;
            }
        }
        if prev != conn.state {
            s = &mut [];
            continue;
        } else {
            break;
        }
    }

    unsafe {
        nw.buf.add(bid);
    }
    nw.advance(user_data, c);
}
