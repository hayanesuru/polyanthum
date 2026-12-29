---
files:
  - "polyanthum/src/net/login.rs"
  - "polyanthum/src/net/has_joined.rs"
  - "polyanthum/src/net/handle.rs"
  - "polyanthum/src/net/handshake.rs"
  - "polyanthum/src/net/configuration.rs"
  - "polyanthum/src/net/packet.rs"
---

# Login must follow the protocol state machine and switch codecs at the right packet

The login sequence moves a connection through `NetworkState`/`LoginState` while
the packet codec changes underneath it (encryption after the key exchange,
compression after `LoginCompression`). A wrong state check lets a client skip
authentication or write into the wrong phase; enabling a codec one packet too
early or too late desyncs the stream. Changes to these handlers and to
`PacketReader`/`PacketWriter` must keep all of these:

1. **Every serverbound packet is gated on the expected state.** `hello` only in
   `LoginState::Hello`, `key` only in `LoginState::Key`, and
   `login_acknowledged` only in `LoginState::Switch`. A packet that arrives in
   another state must write `LoginDisconnect` and set
   `NetworkState::Disconnect` (or, for packets that are deliberately ignored,
   not change state or send a reply). State may change within a handler before
   its response is written, since `PacketReader::read` cannot dispatch another
   packet until the handler returns; what matters is that the response for the
   old state is written before that handler returns and no packet is handled in
   the new state until then. For example, offline `hello` writes
   `LoginCompression`/`LoginFinished` and sets `Switch`, online `hello` writes
   `Hello` and sets `Key`, and only the session-server callback completes
   `LoginState::Auth`.
2. **Compression is announced before it is used.** When
   `network_compression_threshold >= 0`, write `LoginCompression` while the
   connection is still uncompressed, then enable writer compression before
   writing the next outgoing packet (`LoginFinished`), and enable reader
   compression before decoding the next compressed frame. Offline login sets
   the deferred `enable_compress` flag that `handle_packets` applies after
   `c.recv.read` returns; the online callback enables both codecs directly.
   A frame decoded by `PacketReader` must be passed to the
   handler limited to the declared uncompressed length
   (`&mut self.scratch[..uncompressed]`), not the whole reusable `scratch`
   buffer, or stale bytes from a previous frame leak into the packet.
3. **Encryption switches at the key response.** After accepting the client's
   `Key` packet, enable encryption on the writer immediately so every later
   packet is encrypted. Enable it on the reader only after the `Key` packet
   itself has been decoded: `login::Handler` records the key in `secret_key`
   and `handle_packets` calls `c.recv.enable_encryption(k)` after
   `c.recv.read` returns. Both directions must use the same 16-byte key and
   start from the same IV (the key). Never enable encryption before the
   `Key` packet is read, or that packet is decrypted with the wrong state.
4. **An asynchronous auth result belongs to one connection and one attempt.**
   `handle_has_joined` must check `conn.unique_id == cb.id` and that the state
   is still `Login(LoginState::Auth)` before writing. A callback for a closed
   connection or an earlier attempt must not write packets or change state. If
   authentication fails while the state is `Auth`, write `LoginDisconnect`
   and then set `Disconnect`; if another event already set `Disconnect`, do not
   write into it.

Past bugs that broke these rules: enabling writer compression before sending
`LoginCompression` on offline login, passing the whole decompressed `scratch`
buffer to the handler after a shorter frame, and writing packets from a stale
session-server callback after the connection had moved on.

## Example

Incorrect: compression is enabled before `LoginCompression` is written, so the
announcement itself is sent with a data-length prefix the client does not yet
expect.

```rust
if self.threshold >= 0 {
    self.w.w.enable_compress(self.threshold);
    self.w.write(&LoginCompression {
        compression_threshold: self.threshold as u32,
    });
    self.w.write(&LoginFinished { /* ... */ });
}
```

Correct (current offline login path in `polyanthum/src/net/login.rs`):

```rust
if self.threshold >= 0 {
    self.w.write(&LoginCompression {
        compression_threshold: self.threshold as u32,
    });
    self.w.w.enable_compress(self.threshold);
    *self.enable_compress = true;
}
self.w.write(&LoginFinished { /* ... */ });
```
