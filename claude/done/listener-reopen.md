# A listener that stops accepting opens again

Proposed, approved and written 2026-12-11; `cargo test -p lan-http` passed the same day. Done.

## The fault

`tiny_http` 0.12 accepts connections on a thread of its own. On the first error from `accept()`,
that thread logs `Error accepting new client`, hands the error to the queue `recv_timeout` reads,
and exits; the listening socket, owned by that thread, closes with it. `recv_timeout` returns
`Err` only for that error (its `Message::Error` is pushed nowhere else), so an `Err` there always
means the listener is dead.

`lan-http`'s `Listener::serve` takes that `Err`, sleeps and polls again, forever: the process
looks alive, its loopback status may still answer, and nothing on that address accepts again. On
Windows an `accept()` can fail when a client resets its connection before it is accepted, as a
smithy or arena killed mid-request does. Every `Listener` has the fault: the arena's claim
listeners and control, the smithy's page and its arenas' listener.

Found 2026-12-11 while chasing an arena reported as not answering. That one was the machine's
WiFi asleep with the lid closed, not this fault; the fault has not been seen, only read in the
code.

## The fix

`Listener` keeps the address it actually listens on (the port resolved, for a port of `0`) and
its server behind a lock, `RwLock<Option<Arc<tiny_http::Server>>>`:

1. Each turn of `serve` clones the current server's `Arc` under the read lock and waits on it.
2. On `Err`, `serve` calls `reopen` with the server that failed. Under the write lock, if that
   server is still the current one (with `serve_concurrently`, the first thread to see the error
   reopens; the others find a new server and go on):
   - logs once, as a warning, the address and the error;
   - drops the dead server (`None`), so its socket is surely released;
   - binds the same address again, every second until it succeeds or `stop` is raised, the
     failure logged once;
   - logs the address listened on again.
3. A poisoned lock is taken as it is: the server it holds is still usable or replaced.

Nothing changes for callers: `bind`, `port`, `serve` and `serve_concurrently` keep their
signatures. `lan-http` now names `log` itself, already in the workspace and used by `tiny_http`:
nothing new is built.

## The test

An `accept()` error cannot be caused from a test. `reopen` is the part that can be checked: a test
serves on `127.0.0.1:0`, calls `reopen` with the current server as if it had failed, and checks
that a request on the same port is still answered, and that a `reopen` with a server no longer
current (another listener's stands for one) changes nothing.

The test keeps no handle on the failed server: one would hold its socket open, and the bind would
wait forever. A thread of `serve` waiting on it holds it at most 100 ms more, which the retries
cover, so the test may take a second or two. Should Windows refuse the same port again for longer
after a close, the test would hang: then that is the finding, and the plan is revised.

## Steps

1. `crates/lan-http/src/lib.rs`: the lock, `reopen`, `serve` calling it, the test.
2. The developer runs `cargo test -p lan-http`.
3. This document to `done/` once the tests pass.
