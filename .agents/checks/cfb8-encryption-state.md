---
files:
  - "polyanthum/src/cfb8.rs"
---

# AES/CFB8 encryption and decryption must stay exact inverses

Minecraft encrypts every packet byte (including the length prefix) with
AES-128 in CFB8 mode, using the shared 16-byte secret key as both the AES key
and the initial IV. `polyanthum/src/cfb8.rs` has two implementations of the
same cipher: the `ni` module using AES-NI on `x86_64` with the `aes` target
feature, and the portable fallback. A single wrong feedback byte desyncs the
rest of the stream and the client silently drops the connection. Changes to
`cfb8.rs` must keep all of these:

1. **`decode` is the exact inverse of `encode`.** For any key and input
   length (including inputs split across several calls), `encode` and `decode`
   starting from separate copies of the same initial IV must recover the
   original bytes and finish with identical IVs. Each IV must be updated in
   place to the feedback state after the last byte, because
   `PacketReader`/`PacketWriter` keep it across packets; for non-empty input
   that final state is generally not the initial IV.
2. **The feedback byte is the ciphertext.** For each byte, the keystream byte
   is the first byte of `AES(key, state)`. Encoding XORs the plaintext with it
   and appends the resulting ciphertext byte to the state (shift the 16-byte
   state left by one byte, drop the first, append the ciphertext). Decoding
   XORs the ciphertext with the same keystream and appends the original
   ciphertext byte to the state, not the decrypted plaintext byte.
3. **The two implementations agree.** The AES-NI `ni::Key` and the portable
   `Key` must produce the same ciphertext and the same resulting IV for every
   input, including chunked `decode` calls. When you change one, mirror the
   change in the other. The AES-NI `decode` keeps the previous 16 bytes in its
   `buf` window; its `CH` chunking and `PAR` parallel batch must not change
   where the feedback state comes from.
4. **Key expansion and IV setup stay the same.** `Key::new` takes the raw
   16-byte key, and callers initialize `iv` to that same key; do not change
   the round constants, S-box use, or the AES key schedule without updating
   both paths and testing a known-answer vector.

A round-trip test checks that each path recovers its own plaintext. To show the
two implementations agree, compare ciphertext and final IVs from both paths for
the same inputs, or run the same known-answer vectors against both builds; a
self-round-trip in each build does not compare their outputs.

## Example

Incorrect: decoding feeds the decrypted byte back into the shift register, so
the second byte decrypts with the wrong state.

```rust
for x in cipher.iter_mut() {
    let o = unsafe { encrypt128(*iv, self) };
    *x ^= o;
    iv.rotate_left(1);
    iv[15] = *x; // plaintext, not ciphertext
}
```

Correct (current portable `Key::decode`):

```rust
for x in cipher.iter_mut() {
    let o = unsafe { encrypt128(*iv, self) };
    let y = *x;
    *x ^= o;
    iv.rotate_left(1);
    iv[15] = y;
}
```
