use crate::net::{ConnectionAndCodec, ExtOp, NetworkWorker, ext, op, oserr};
use alloc::collections::VecDeque;
use io_uring::{opcode, squeue};
use slab::Slab;
use std::net::Shutdown;

pub fn handle_cancel_recv(nw: &mut NetworkWorker, user_data: u64, result: i32) {
    let c = match nw.connections.get_mut(user_data as usize) {
        Some(x) => x,
        None => {
            warn!("invalid key entity={user_data}");
            return;
        }
    };
    if result == -libc::EALREADY {
        if let Some(s) = c.so.as_mut() {
            let _ = s.shutdown(Shutdown::Both);
        }
    } else if result < 0 {
        error!("cancel recv failed entity={user_data} {}", oserr(result));
    }

    c.rc -= 1;
}

pub fn handle_cancel_send(nw: &mut NetworkWorker, user_data: u64, result: i32) {
    let c = match nw.connections.get_mut(user_data as usize) {
        Some(x) => x,
        None => {
            warn!("invalid key entity={user_data}");
            return;
        }
    };
    if result == -libc::EALREADY {
        if let Some(s) = c.so.as_mut() {
            let _ = s.shutdown(Shutdown::Both);
        }
    } else if result < 0 {
        error!("cancel send {}", oserr(result));
    }

    c.rc -= 1;
}

pub fn on_close(
    c: &mut ConnectionAndCodec,
    e: &mut Slab<(u64, ExtOp)>,
    backlog: &mut VecDeque<squeue::Entry>,
    user_data: u64,
) {
    if c.close {
        return;
    }
    c.close = true;
    c.starved = false;
    if c.recv_s {
        c.rc += 1;
        op(
            opcode::AsyncCancel::new(user_data).build(),
            ext(ExtOp::CancelRecv, e, user_data),
            backlog,
        );
    }
    if c.send_s {
        c.rc += 1;
        op(
            opcode::AsyncCancel::new(c.send_op).build(),
            ext(ExtOp::CancelSend, e, user_data),
            backlog,
        );
    }
}

pub fn handle_close(nw: &mut NetworkWorker, user_data: u64, result: i32) {
    match nw.connections.try_remove(user_data as usize) {
        Some(x) => x,
        None => {
            warn!("invalid key entity={user_data}");
            return;
        }
    };
    if result < 0 {
        warn!("close failed entity={user_data} {}", oserr(result));
    } else {
        info!("remove connection entity={user_data}");
    }
}
