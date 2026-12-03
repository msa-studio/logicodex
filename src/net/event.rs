// =========================================================================
// Network Reactor: Event Types
//
// Event produced by the Reactor when epoll_wait() detects
// a change on a file descriptor. Each event is processed
// deterministically — no race conditions.
// =========================================================================

/// Kinds of network events handled by the Reactor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    /// Data available to read from fd
    Readable,
    /// fd ready for writing
    Writable,
    /// Error occurred on fd
    Error,
    /// Connection closed by the other side (peer hangup)
    Hangup,
    /// Connection ended (timeout or forcibly closed)
    Closed,
}

/// One event from the Reactor — related to one fd and one event kind.
#[derive(Debug, Clone)]
pub struct Event {
    /// File descriptor involved
    pub fd: i32,
    /// Event kind
    pub kind: EventKind,
    /// Extra data (bytes available for Read, error code for Error)
    pub data: i64,
}

impl Event {
    /// Create a new event.
    pub fn new(fd: i32, kind: EventKind, data: i64) -> Self {
        Self { fd, kind, data }
    }

    /// Does this event indicate the connection has ended?
    pub fn is_terminal(&self) -> bool {
        matches!(self.kind, EventKind::Hangup | EventKind::Closed | EventKind::Error)
    }

    /// Can this event read data?
    pub fn is_readable(&self) -> bool {
        self.kind == EventKind::Readable
    }

    /// Can this event write data?
    pub fn is_writable(&self) -> bool {
        self.kind == EventKind::Writable
    }
}

/// Decision on the action after processing one event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Continue monitoring this fd
    Keep,
    /// Close the fd and remove it from the Reactor (RAII cleanup)
    Close,
    /// Change interest — monitor only Read or only Write
    Reregister { read: bool, write: bool },
}
