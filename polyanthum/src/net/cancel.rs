use crate::net::{ConnectionAndCodec, ExtOp, ext, op, oserr};
use alloc::collections::VecDeque;
use io_uring::{opcode, squeue};
use slab::Slab;
use std::net::Shutdown;

pub fn handle_cancel_recv(c: &mut ConnectionAndCodec, user_data: u64, result: i32) {
    if result == -libc::EALREADY {
        if let Some(s) = c.so.as_mut() {
            let _ = s.shutdown(Shutdown::Both);
        }
    } else if result < 0 {
        error!("cancel recv failed entity={user_data} {}", oserr(result));
    }
}

pub fn handle_cancel_send(c: &mut ConnectionAndCodec, user_data: u64, result: i32) {
    if result == -libc::EALREADY {
        if let Some(s) = c.so.as_mut() {
            let _ = s.shutdown(Shutdown::Both);
        }
    } else if result < 0 {
        error!("cancel send failed entity={user_data} {}", oserr(result));
    }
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

pub fn handle_close(connections: &mut Slab<ConnectionAndCodec>, user_data: u64, result: i32) {
    match connections.try_remove(user_data as usize) {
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
