# netq record format (frozen)

Contract between Rust (`crates/rzmc-plugin-host/src/netq.rs`, `addons/rzmc-bukkit/src/net.rs`) and the Java net layer.

## Natives

Declared on `dev.rzmc.bridge.Natives`. Both buffers must be direct. Position and limit are ignored: Rust always works from index 0.

```java
static native int netPoll(ByteBuffer out, long timeoutMillis);
static native int netPush(ByteBuffer in, int length);
```

`netPoll` writes as many whole records as fit, back to back, starting at index 0.

| Return | Meaning |
|---|---|
| `> 0` | bytes written |
| `0` | timeout, nothing queued |
| `-1` | the queue is stopped, or `out` is not a direct buffer; leave the loop |
| `< -1` | the next record needs `-return` bytes; retry with a buffer at least that big. Nothing was consumed |

`timeoutMillis < 0` blocks until a record arrives or the queue stops, `0` does not block. Exactly one thread may call `netPoll`; it hands records to event loops itself, keeping the order per connection.

`netPush` reads `length` bytes holding one or more whole records. It returns the number of records accepted, or `-1` at the first malformed or unknown record (records before it stay accepted). It never blocks on the tick or on a connection and may be called from any thread.

## Record

Little endian, no padding, no alignment. Java must use `order(ByteOrder.LITTLE_ENDIAN)`.

| Offset | Size | Field |
|---|---|---|
| 0 | 1 | `kind` |
| 1 | 8 | `conn` connection id |
| 9 | 4 | `seq` |
| 13 | 1 | `state` |
| 14 | 4 | `len` |
| 18 | `len` | `data` |

`state`: 0 handshake, 1 status, 2 login, 3 transfer, 4 configuration, 5 play.

A **packet** is `VarInt id` followed by the payload: uncompressed, unencrypted, without a length prefix, in the 26.4.1 layout (protocol 779). VarInt and everything else inside a packet keeps the Minecraft big endian encoding.

A **list** is zero or more `[u32 len][len bytes]`, little endian, filling `data` exactly.

## Rust to Java

`state` is the connection state at the time the record was queued.

| Kind | Value | `seq` | `data` |
|---|---|---|---|
| `OPEN` | 1 | 0 | `i32 protocol` (the client's real protocol), `u16 port`, then the IP address as UTF-8 (rest of `data`) |
| `STATE` | 2 | 0 | empty; `state` is the new state |
| `PLAYER` | 3 | 0 | `u64 uuidMost`, `u64 uuidLeast`, `i32 entityId`, then the name as UTF-8 (rest) |
| `OUT` | 4 | request id | one packet, server to client |
| `IN` | 5 | request id | one packet, client to server |
| `CLOSE` | 6 | 0 | empty; drop the pipeline, send nothing more for this `conn` |

`seq` counts per connection, is shared by `OUT` and `IN`, and starts at 1.

`OPEN`, `STATE`, `PLAYER` and `CLOSE` are sent for every connection whether or not it is intercepted. `OPEN` is queued when the handshake packet arrives, before that packet's `IN` record; its `STATE` follows. `OUT` and `IN` are only sent while the connection is intercepted.

## Java to Rust

`state` is ignored; write 0.

| Kind | Value | `seq` | `data` |
|---|---|---|---|
| `OUT_RESULT` | 16 | of the `OUT` | list of packets to send in its place: empty drops it, one passes or replaces it, more add packets after it |
| `IN_RESULT` | 17 | of the `IN` | list of packets the server handles in its place, same rules |
| `OUT_INJECT` | 18 | 0 | one packet, appended to the connection's send queue; it is not sent back as `OUT` |
| `IN_INJECT` | 19 | 0 | one packet, handled by the server as if received; it is not sent back as `IN` |
| `CLOSE_REQ` | 20 | 0 | disconnect reason as a JSON text component, UTF-8 |
| `NET_WANTS` | 21 | 0 | one byte, 0 or 1 |
| `DRAINED` | 22 | 0 | empty |

## Rules

- Every `OUT` and `IN` needs exactly one result with the same `conn` and `seq`. Writes made during the synchronous pipeline dispatch go into that result; later writes are `OUT_INJECT` / `IN_INJECT`.
- Rust waits 5 seconds for a result, then passes the original packet through and ignores a late result.
- Rust holds back the connection's next packet in a direction until the current one is answered, so at most one `OUT` per connection is in flight in play. Login and configuration have the same property.
- `NET_WANTS 1` starts interception from the next packet Rust queues or reads. `NET_WANTS` with `conn = 0xFFFFFFFFFFFFFFFF` sets the default for connections opened afterwards; the initial default is off. A packet plugin that must see the handshake sets the default before the client connects.
- `NET_WANTS 0` keeps `OUT` and `IN` coming until Java answers with `DRAINED`, which it sends once its pipeline holds no more packets for that connection. `NET_WANTS 1` before `DRAINED` cancels the drain. A `DRAINED` without a pending drain is ignored.
- `OUT_INJECT`, `IN_INJECT` and `CLOSE_REQ` only take effect once `PLAYER` was sent. Before that they are dropped, so login and configuration handlers must answer inside `OUT_RESULT` / `IN_RESULT`.
- Bundle delimiters the server puts around entity motion packets are added after interception and never appear as `OUT`. Delimiters queued as ordinary packets do.
- Dropping a chunk batch start (by an empty result) also drops that batch's chunks.
