---
files:
  - "polyanthum/src/net.rs"
  - "polyanthum/src/net/**/*.rs"
---

# io_uring operations must keep their memory valid and stop at close

`polyanthum` handles connections with io_uring. Each submitted operation
(`Send`, `RecvMulti`, `AsyncCancel`, `Close`, `SetSockOpt`, and the `ext` slab
entries for work that runs off the ring, such as `HasJoined`) is still in
progress until its completion arrives. A connection is removed from the
`connections` slab only when its `Close` completion is handled. Changes to the
connection handlers must keep all of these:

1. **Memory handed to an in-flight operation is not moved, changed or
   freed.** A `Send` points directly into `PacketWriter`'s buffer. While
   `c.send_s` is set, nothing may reallocate or overwrite that buffer. New
   packets go to `next`, and `advance` calls `flush()` only when `!c.send_s`.
   The same goes for buffer-ring entries: take the buffer when its completion
   arrives (`nw.buf.take()` on `buffer_select`), keep `(entity, bid, len)` in
   `nw.queue` until `handle_packets` has read it, and return it with
   `nw.buf.add` only after those bytes are used, including when the connection
   is gone.
2. **Every in-flight operation and queued job owns one `rc` reference.**
   Submitting `Send` sets `send_s`, `send_op` and increments `rc`; submitting
   `RecvMulti` sets `recv_s` and increments `rc`; queuing a received buffer
   increments `rc` and `queue`; a starved retry increments `rc` and pushes to
   `nw.starved`; `ext` operations that delay closure (`Send`, `CancelRecv`,
   `CancelSend`, `SetSockOpt`) hold one `rc` reference. `Close` is terminal:
   `advance` submits it only after `rc == 0`, and its completion removes the
   connection instead of decrementing `rc`. `HasJoined` is weak and holds no
   reference. Each counted completion clears its flag and decrements `rc`:
   `send_s` in `handle_send`,
   `recv_s` only when `!cqueue::more(flags)` in `handle_recv`, `queue` in
   `handle_packets`, and the retry reference in `recv_multi`. A reference that
   is never released keeps `rc != 0`, so `advance` never submits `Close`.
   Separately, remove every `ext` slab entry when its completion is handled
   (in `wait`, after `!cqueue::more(flags)`) and also when the work is never
   submitted, for example if sending to the HTTP thread fails in `login.rs`.
   `ext` does not count toward `rc`; a forgotten entry leaks slab storage for
   the life of the worker.
3. **No new I/O after closing begins.** `on_close` sets `c.close` and cancels
   outstanding `recv_s`/`send_s` operations with `AsyncCancel`, incrementing
   `rc` for each cancel. After that, do not submit a replacement `Send` or
   `RecvMulti`: `advance` guards on `!c.close`, `recv_multi` skips a closed
   connection and calls `advance`, `handle_recv` returns after `advance` when
   closed, and `handle_send` returns before retrying. Discard late receive data
   rather than queueing it. Submit `Close` only once in `advance`, when
   `c.close && !c.close_s && c.rc == 0`, and never close the descriptor while
   an operation still uses it.
4. **Errors end in a defined state.** Fatal send and receive errors call
   `on_close`. Recoverable results re-arm later instead of closing: `-ENOBUFS`
   is queued in `nw.starved` for another receive attempt, transient accept
   errors set `nw.accept_retry`, and a failed `SetSockOpt` only logs and still
   schedules the first receive. Retries must not run in a tight loop, and a
   completion must clear the operation's flag (`send_s`/`recv_s`) before any
   re-arm. `-ECANCELED` after close is expected.

If one of these breaks, the result is use-after-free or corrupted packets on
the wire, or sockets and connection entries that a stalled peer can keep alive
forever.

## Example

Incorrect: submitting a second `Send` while one is pending, or after `on_close`
has cancelled the first, reuses or mutates the buffer that the in-flight send
points into.

```rust
if !c.send.is_empty() {
    let buf = c.send.flush();
    let n = ext(ExtOp::Send, &mut self.ext, entity);
    // submit Send ...
    c.send_op = n;
}
```

Correct (current `advance`):

```rust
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
}
```
