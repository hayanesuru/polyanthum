mod accept;
mod buf;
mod cancel;
mod configuration;
mod handle;
mod handshake;
mod has_joined;
mod login;
mod packet;
mod status;

use crate::config::Config;
use crate::http::Task;
use crate::http::has_joined::HasJoinedCallback;
use crate::net::accept::handle_accept;
use crate::net::buf::Buf;
use crate::net::cancel::{handle_cancel_recv, handle_cancel_send, handle_close, on_close};
use crate::net::handle::handle_packets;
use crate::net::has_joined::handle_has_joined;
use crate::net::packet::{Compressor, Decompressor, PacketReader, PacketWriter};
use crate::rng::WyRand;
use crate::signal::{running, stop};
use alloc::collections::VecDeque;
use alloc::sync::Arc;
use core::net::Ipv6Addr;
use core::time::Duration;
use haya_protocol::profile::GameProfile;
use haya_protocol::types::Id;
use io_uring::types::{Fd, TimeoutFlags, Timespec};
use io_uring::{IoUring, Submitter, cqueue, opcode, squeue};
use mser::Write;
use slab::Slab;
use std::io::{Error, Result};
use std::net::{TcpListener, TcpStream};
use std::os::fd::{AsRawFd, IntoRawFd};
use std::sync::{OnceLock, mpsc};
use std::time::SystemTime;

const LISTENER: u64 = u64::MAX;
const TICK: u64 = u64::MAX - 2;
const EXT: u64 = 1 << (u64::BITS - 1);
const READ_TIMEOUT: u64 = 20 * 30;

pub struct NetworkHandler {
    ring: IoUring<squeue::Entry, cqueue::Entry>,
    connections: Slab<ConnectionAndCodec>,
    nw: NetworkWorker,
}

struct PacketSender<'a> {
    w: &'a mut PacketWriter,
    c: &'a mut Compressor,
}

impl<'a> PacketSender<'a> {
    #[inline]
    pub fn write<T: Id + Write + ?Sized>(&mut self, data: &T) {
        self.w.write(data, self.c);
    }
}

pub struct NetworkWorker {
    listener: Option<TcpListener>,
    accept_retry: bool,
    backlog: VecDeque<squeue::Entry>,
    buf: Buf,
    queue: VecDeque<(u64, u16, u32)>,
    starved: VecDeque<u64>,
    ext: Slab<(u64, ExtOp)>,
    c: Config,
    status: String,
    key: rsa::PrivateKey,
    der: Vec<u8>,
    rng: WyRand,
    http: mpsc::Sender<Task>,
    fd: Fd,
    next_id: u64,
    compressor: Compressor,
    decompressor: Decompressor,
    tick: u64,
}

#[derive(Clone, Copy)]
enum ExtOp {
    Send,
    Close,
    CancelRecv,
    CancelSend,
    SetSockOpt,
    /// Weak
    HasJoined,
}

struct ConnectionAndCodec {
    so: Option<TcpStream>,
    recv: PacketReader,
    send: PacketWriter,
    starved: bool,
    eof: bool,
    queue: u32,
    recv_s: bool,
    send_op: u64,
    send_s: bool,
    close_s: bool,
    close: bool,
    rc: u32,
    last_read_tick: u64,
    conn: Connection,
}

struct Connection {
    ip: Ipv6Addr,
    port: u16,
    state: NetworkState,
    profile: Option<GameProfile>,
    challenge: [u8; 4],
    unique_id: u64,
    has_joined: Option<Arc<OnceLock<HasJoinedCallback>>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NetworkState {
    Handshake,
    Status,
    Login(LoginState),
    Configuration,
    Play,
    Disconnect,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LoginState {
    Hello,
    Key,
    Auth,
    Switch,
}

fn fd(s: &TcpStream) -> Fd {
    Fd(s.as_raw_fd())
}

fn oserr(e: i32) -> Error {
    Error::from_raw_os_error(-e)
}

#[inline]
fn ext(op: ExtOp, ext: &mut Slab<(u64, ExtOp)>, user_data: u64) -> u64 {
    let e = ext.vacant_entry();
    let ext = (e.key() as u64) | EXT;
    e.insert((user_data, op));
    ext
}

fn op(mut e: squeue::Entry, user_data: u64, backlog: &mut VecDeque<squeue::Entry>) {
    e.set_user_data(user_data);
    backlog.push_back(e);
}

impl NetworkHandler {
    pub fn new(c: Config, http: mpsc::Sender<Task>) -> Result<Self> {
        let listener = TcpListener::bind(c.addr)?;
        let ring = IoUring::builder()
            .setup_cqsize(8192)
            .setup_coop_taskrun()
            .setup_defer_taskrun()
            .setup_single_issuer()
            .dontfork()
            .build(4096)?;
        let buf = Buf::new(1024)?;
        let backlog = VecDeque::with_capacity(4096);
        unsafe {
            ring.submitter().register_buf_ring_with_flags(
                buf.ring() as u64,
                buf.len(),
                buf.group(),
                0,
            )?;
        }
        match listener.local_addr() {
            Ok(x) => info!("listening on {x}"),
            Err(e) => warn!("failed getsockname {e}"),
        }
        let mut r: chacha20::ChaCha20Rng = rand::make_rng();
        let key = match rsa::PrivateKey::new(&mut r, 1024) {
            Ok(x) => x,
            Err(e) => {
                error!("{e}");
                return Err(Error::other("rsa"));
            }
        };
        let pk = rsa::PrivateKey::to_public_key(&key);
        let der = match rsa::pkcs8::EncodePublicKey::to_public_key_der(&pk) {
            Ok(x) => x.to_vec(),
            Err(e) => {
                error!("{e}");
                return Err(Error::other("rsa der"));
            }
        };
        let mut nw = NetworkWorker {
            listener: Some(listener),
            accept_retry: true,
            backlog,
            buf,
            ext: Slab::with_capacity(4096),
            status: String::with_capacity(128),
            compressor: Compressor::new(if c.network_compression_level < 0 {
                4
            } else {
                c.network_compression_level.min(9)
            }),
            decompressor: Decompressor::new(),
            c,
            key,
            der,
            rng: WyRand::new(rand::Rng::next_u64(&mut r)),
            http,
            fd: Fd(ring.as_raw_fd()),
            next_id: 0,
            queue: VecDeque::new(),
            starved: VecDeque::new(),
            tick: 0,
        };
        status::create_status(&mut nw.status, nw.c.max_players, 0, &nw.c.motd, false);
        Ok(Self {
            ring,
            nw,
            connections: Slab::with_capacity(4096),
        })
    }

    pub fn run(mut self) {
        let mut prev = SystemTime::now();
        let tick_per = Duration::from_millis(50);
        let (mut s, mut sq, mut cq) = self.ring.split();
        while running() {
            let mut next = match prev.checked_add(tick_per) {
                Some(x) => x,
                None => {
                    error!("add time failed");
                    break;
                }
            };
            let now = SystemTime::now();
            match next.duration_since(now) {
                Ok(_) => (),
                Err(e) => {
                    if e.duration() >= tick_per.saturating_mul(5) {
                        next = now;
                    }
                }
            }
            prev = next;
            let timeout = match next.duration_since(SystemTime::UNIX_EPOCH) {
                Ok(x) => x,
                Err(e) => {
                    error!("time before unix epoch: {e}");
                    stop();
                    return;
                }
            };
            self.nw
                .wait(timeout, &mut self.connections, &mut s, &mut sq, &mut cq);
            self.nw.tick_conn(&mut self.connections);
            self.nw.tick += 1;
        }
    }
}

impl NetworkWorker {
    fn wait(
        &mut self,
        timeout: Duration,
        connections: &mut Slab<ConnectionAndCodec>,
        sub: &mut Submitter,
        sq: &mut squeue::SubmissionQueue,
        cq: &mut cqueue::CompletionQueue,
    ) {
        let timespec = Timespec::new()
            .sec(timeout.as_secs())
            .nsec(timeout.subsec_nanos());
        op(
            opcode::Timeout::new(&timespec)
                .flags(TimeoutFlags::REALTIME | TimeoutFlags::ABS)
                .build(),
            TICK,
            &mut self.backlog,
        );

        if self.accept_retry {
            self.accept_retry = false;
            accept(self);
        }

        let mut ready = false;
        loop {
            loop {
                sq.sync();
                while self
                    .backlog
                    .pop_front_if(|x| unsafe { sq.push(x).is_ok() })
                    .is_some()
                {}
                sq.sync();
                if self.backlog.is_empty() {
                    break;
                }
                match sub.submit() {
                    Ok(n) if n > 0 => (),
                    _ => break,
                }
            }

            // get events require 1
            match sub.submit_and_wait(1) {
                Ok(0) => (),
                Ok(_) => (),
                Err(ref e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::ResourceBusy
                            | std::io::ErrorKind::Interrupted
                            | std::io::ErrorKind::WouldBlock
                    ) => {}
                Err(e) => {
                    error!("enter failed {e}");
                    stop();
                    return;
                }
            }
            cq.sync();
            for entry in &mut *cq {
                let id = entry.user_data();
                let result = entry.result();
                let flags = entry.flags();

                if id == LISTENER {
                    handle_accept(self, connections, result, flags);
                } else if id == TICK {
                    ready = true;
                    if result == -libc::ETIME {
                    } else if result < 0 {
                        warn!("tick timeout failed {}", oserr(result));
                    }
                } else if (id & EXT) == 0 {
                    handle_recv(self, connections, id, flags, result);
                } else if let Some(&(entity, e)) = self.ext.get((id & !EXT) as usize) {
                    self.dispatch(connections, result, entity, e);
                    if !cqueue::more(flags) {
                        let _ = self.ext.try_remove((id & !EXT) as usize);
                    }
                } else {
                    warn!("invalid key {}", id & !EXT);
                }
            }
            while let Some((entity, bid, len)) = self.queue.pop_front() {
                handle_packets(self, connections, entity, bid, len);
            }
            self.recv_multi(connections);
            cq.sync();
            if ready {
                return;
            }
        }
    }

    fn dispatch(
        &mut self,
        connections: &mut Slab<ConnectionAndCodec>,
        result: i32,
        entity: u64,
        e: ExtOp,
    ) {
        let c = match connections.get_mut(entity as usize) {
            Some(x) => x,
            None => {
                warn!("invalid key entity={entity}");
                return;
            }
        };
        match e {
            ExtOp::HasJoined => (),
            ExtOp::Close => {
                handle_close(connections, entity, result);
                return;
            }
            _ => c.rc -= 1,
        }
        match e {
            ExtOp::Send => handle_send(self, c, entity, result),
            ExtOp::CancelRecv => handle_cancel_recv(c, entity, result),
            ExtOp::CancelSend => handle_cancel_send(c, entity, result),
            ExtOp::SetSockOpt => handle_setsockopt(self, c, entity, result),
            ExtOp::HasJoined => handle_has_joined(self, c, entity, result),
            ExtOp::Close => {}
        }
        self.advance(entity, c);
    }

    fn advance(&mut self, entity: u64, c: &mut ConnectionAndCodec) {
        if c.eof && c.queue == 0 {
            on_close(c, &mut self.ext, &mut self.backlog, entity);
        }
        if !c.close
            && !c.send.is_empty()
            && let Some(so) = c.so.as_ref()
            && !c.eof
        {
            if !c.send_s {
                let buf = c.send.flush();
                let n = ext(ExtOp::Send, &mut self.ext, entity);
                op(
                    opcode::Send::new(fd(so), buf.as_ptr(), buf.len() as u32).build(),
                    n,
                    &mut self.backlog,
                );
                c.send_op = n;
                c.send_s = true;
                c.rc += 1;
            }
        } else if let NetworkState::Disconnect = c.conn.state
            && !c.close
        {
            on_close(c, &mut self.ext, &mut self.backlog, entity);
        }
        if !c.close || c.close_s || c.rc != 0 {
            return;
        }
        c.close_s = true;
        if let Some(so) = c.so.take() {
            op(
                opcode::Close::new(Fd(so.into_raw_fd())).build(),
                ext(ExtOp::Close, &mut self.ext, entity),
                &mut self.backlog,
            );
        }
    }

    fn recv_multi(&mut self, connections: &mut Slab<ConnectionAndCodec>) {
        let mut b = self.buf.free();
        while b > 0 {
            let Some(user_data) = self.starved.pop_front() else {
                break;
            };
            let Some(conn) = connections.get_mut(user_data as usize) else {
                continue;
            };
            let Some(so) = conn.so.as_ref() else { continue };
            conn.rc -= 1;
            if conn.close {
                self.advance(user_data, conn);
                continue;
            }
            conn.starved = false;
            if !conn.recv_s {
                conn.rc += 1;
                conn.recv_s = true;
                op(
                    opcode::RecvMulti::new(fd(so), self.buf.group()).build(),
                    user_data,
                    &mut self.backlog,
                );
            }
            b -= 1;
        }
    }

    fn tick_conn(&mut self, connections: &mut Slab<ConnectionAndCodec>) {
        for (user_data, c) in connections.iter_mut() {
            if c.close {
                continue;
            }
            if c.last_read_tick + READ_TIMEOUT < self.tick {
                on_close(c, &mut self.ext, &mut self.backlog, user_data as u64);
                self.advance(user_data as u64, c);
                continue;
            }
        }
    }
}

fn accept(nw: &mut NetworkWorker) {
    if let Some(listener) = &nw.listener {
        op(
            opcode::AcceptMulti::new(Fd(listener.as_raw_fd())).build(),
            LISTENER,
            &mut nw.backlog,
        )
    }
}

fn handle_recv(
    nw: &mut NetworkWorker,
    connections: &mut Slab<ConnectionAndCodec>,
    user_data: u64,
    flags: u32,
    result: i32,
) {
    let bid = cqueue::buffer_select(flags);
    if bid.is_some() {
        nw.buf.take();
    }
    let c = match connections.get_mut(user_data as usize) {
        Some(x) => x,
        None => match bid {
            Some(group) => unsafe {
                nw.buf.add(group);
                return;
            },
            _ => {
                warn!("invalid key entity={user_data}");
                return;
            }
        },
    };
    if !cqueue::more(flags) {
        c.rc -= 1;
        c.recv_s = false;
    }
    if let Some(group) = bid {
        if result > 0 && !c.close {
            c.rc += 1;
            c.queue += 1;
            nw.queue.push_back((user_data, group, result as u32));
            c.last_read_tick = nw.tick;
        } else {
            unsafe {
                nw.buf.add(group);
            }
        }
    }
    if c.close {
        nw.advance(user_data, c);
        return;
    }
    if result == -libc::ENOBUFS {
        c.rc += 1;
        c.starved = true;
        nw.starved.push_back(user_data);
    } else if result < 0 {
        if result != -libc::ECANCELED {
            warn!("recv failed entity={user_data} {}", oserr(result));
        }
        on_close(c, &mut nw.ext, &mut nw.backlog, user_data);
    } else if result == 0 {
        c.eof = true;
    } else if !c.recv_s {
        c.rc += 1;
        c.starved = true;
        nw.starved.push_back(user_data);
    }
    nw.advance(user_data, c);
}

fn handle_setsockopt(
    nw: &mut NetworkWorker,
    c: &mut ConnectionAndCodec,
    user_data: u64,
    result: i32,
) {
    if result < 0 {
        debug!("failed to set tcp_nodelay=1 {}", oserr(result));
    }
    c.rc += 1;
    c.starved = true;
    nw.starved.push_back(user_data);
}

fn handle_send(nw: &mut NetworkWorker, c: &mut ConnectionAndCodec, user_data: u64, result: i32) {
    c.send_s = false;
    if c.close {
        return;
    }
    if result < 0 {
        if result != -libc::ECANCELED {
            warn!("send failed entity={user_data} {}", oserr(result));
        }
        on_close(c, &mut nw.ext, &mut nw.backlog, user_data);
    } else if result == 0 {
        c.eof = true;
    } else {
        c.send.on_write(result as usize);
    }
}
