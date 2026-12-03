// =========================================================================
// Network Reactor: RAII Connection
//
// "Killer Feature": every connection = an RAII object.
// If a connection ends (timeout, dropped, malicious), the object is dropped
// deterministically. close(fd) + remove the record in the Reactor.
// No socket leak. No GC. 100% deterministic.
//
// Taint State Machine:
//   Healthy → Suspicious → Closing
//      ↑______________|
//   Healthy = normal operation
// Suspicious = anomalous pattern detected (can return to Healthy)
// Closing = will be dropped (deterministic cleanup)
// =========================================================================

use super::event::{Action, Event, EventKind};
use super::policy::{BackpressureDecision, PolicyConfig};

/// Taint state of one connection.
/// State machine: Healthy → Suspicious → Closing
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaintState {
    /// Normal operation — no issue
    Healthy,
    /// Anomalous pattern detected — may return to Healthy or go to Closing
    Suspicious,
    /// Will be dropped — deterministic cleanup imminent
    Closing,
}

impl TaintState {
    /// Is the connection still active (can read/write)?
    pub fn is_active(&self) -> bool {
        !matches!(self, TaintState::Closing)
    }

    /// Does the connection need closer monitoring?
    pub fn requires_monitoring(&self) -> bool {
        matches!(self, TaintState::Suspicious)
    }

    /// Switch to Closing if Suspicious for too long.
    pub fn escalate(self) -> Self {
        match self {
            TaintState::Healthy => TaintState::Healthy,
            TaintState::Suspicious => TaintState::Closing,
            TaintState::Closing => TaintState::Closing,
        }
    }

    /// Recover from Suspicious to Healthy.
    pub fn recover(self) -> Self {
        match self {
            TaintState::Suspicious => TaintState::Healthy,
            other => other,
        }
    }
}

impl Default for TaintState {
    fn default() -> Self {
        TaintState::Healthy
    }
}

// ─── Connection ───
/// One network connection managed by the Reactor.
/// RAII: when the Connection is dropped, the fd is closed automatically.
pub struct Connection {
    /// File descriptor (opaque — users cannot access it directly)
    fd: i32,
    /// Port that is bound
    pub port: u16,
    /// Name of the service that handles this connection
    pub service_name: String,
    /// Taint state (Healthy/Suspicious/Closing)
    pub taint: TaintState,
    /// Number of bytes received
    pub bytes_received: u64,
    /// Number of bytes sent
    pub bytes_sent: u64,
    /// Number of consecutive errors
    pub consecutive_errors: u32,
    /// Timestamp when the connection was created (ms since epoch)
    pub created_at_ms: u64,
    /// Timestamp of the last activity (ms since epoch)
    pub last_activity_ms: u64,
    /// Policy configuration
    config: PolicyConfig,
    /// Already closed? (avoid double-close)
    closed: bool,
}

impl Connection {
    /// Create a new Connection (from accept()).
    pub fn new(fd: i32, port: u16, service_name: impl Into<String>, config: PolicyConfig) -> Self {
        let now = now_ms();
        Self {
            fd,
            port,
            service_name: service_name.into(),
            taint: TaintState::Healthy,
            bytes_received: 0,
            bytes_sent: 0,
            consecutive_errors: 0,
            created_at_ms: now,
            last_activity_ms: now,
            config,
            closed: false,
        }
    }

    /// Read data from the connection. Returns the bytes read.
    /// Uses SYS_RECVFROM syscall directly (no libc).
    pub fn read(&mut self, buf: &mut [u8]) -> Result<usize, ConnectionError> {
        if !self.taint.is_active() {
            return Err(ConnectionError::ConnectionClosed);
        }
        let n = unsafe {
            crate::os::syscall::sys_recv(self.fd, buf.as_mut_ptr(), buf.len(), 0)
        };
        if n < 0 {
            self.consecutive_errors += 1;
            if self.consecutive_errors >= 3 {
                self.taint = TaintState::Closing;
            }
            Err(ConnectionError::ReadTimeout)
        } else if n == 0 {
            // Peer closed connection
            self.taint = TaintState::Closing;
            Err(ConnectionError::ConnectionClosed)
        } else {
            let n = n as usize;
            self.bytes_received += n as u64;
            self.last_activity_ms = now_ms();
            self.consecutive_errors = 0;
            Ok(n)
        }
    }

    /// Write data to the connection.
    /// Uses SYS_SENDTO syscall directly (no libc).
    pub fn write(&mut self, buf: &[u8]) -> Result<usize, ConnectionError> {
        if !self.taint.is_active() {
            return Err(ConnectionError::ConnectionClosed);
        }
        let n = unsafe {
            crate::os::syscall::sys_send(self.fd, buf.as_ptr(), buf.len(), 0)
        };
        if n < 0 {
            self.consecutive_errors += 1;
            if self.consecutive_errors >= 3 {
                self.taint = TaintState::Closing;
            }
            Err(ConnectionError::WriteTimeout)
        } else {
            let n = n as usize;
            self.bytes_sent += n as u64;
            self.last_activity_ms = now_ms();
            self.consecutive_errors = 0;
            Ok(n)
        }
    }

    /// Process one event from the Reactor.
    pub fn handle_event(&mut self, event: &Event) -> Action {
        match event.kind {
            EventKind::Readable => {
                // Read data
                Action::Keep
            }
            EventKind::Writable => {
                Action::Keep
            }
            EventKind::Error => {
                self.consecutive_errors += 1;
                if self.consecutive_errors >= 3 {
                    self.taint = TaintState::Closing;
                    Action::Close
                } else {
                    Action::Keep
                }
            }
            EventKind::Hangup | EventKind::Closed => {
                self.taint = TaintState::Closing;
                Action::Close
            }
        }
    }

    /// Check timeout — switch to Closing if idle for too long.
    pub fn check_timeout(&mut self) -> Action {
        let idle = now_ms() - self.last_activity_ms;
        if idle > self.config.read_timeout_ms {
            self.taint = TaintState::Closing;
            Action::Close
        } else {
            Action::Keep
        }
    }

    /// Check taint — process the state machine.
    pub fn check_taint(&mut self) -> Action {
        match self.taint {
            TaintState::Closing => Action::Close,
            TaintState::Suspicious => {
                // Suspicious for too long → Closing
                let idle = now_ms() - self.last_activity_ms;
                if idle > self.config.read_timeout_ms / 2 {
                    self.taint = TaintState::Closing;
                    Action::Close
                } else {
                    Action::Keep
                }
            }
            TaintState::Healthy => Action::Keep,
        }
    }

    /// Apply the backpressure policy.
    pub fn apply_backpressure(&self, decision: BackpressureDecision) -> Action {
        match decision {
            BackpressureDecision::Close => Action::Close,
            BackpressureDecision::Wait => Action::Keep,
            BackpressureDecision::Drop => Action::Keep,
            BackpressureDecision::Reject => Action::Keep,
            BackpressureDecision::Proceed => Action::Keep,
        }
    }

    /// Close the connection (manual — usually done by Drop).
    /// Uses SYS_CLOSE syscall directly.
    pub fn shutdown(&mut self) {
        if !self.closed {
            self.closed = true;
            self.taint = TaintState::Closing;
            crate::os::syscall::sys_close(self.fd);
        }
    }

    /// Get the fd (read-only reference).
    pub fn fd(&self) -> i32 {
        self.fd
    }

    /// Check whether the connection is already closed.
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// Age of the connection in ms.
    pub fn age_ms(&self) -> u64 {
        now_ms() - self.created_at_ms
    }

    /// Idle time in ms.
    pub fn idle_ms(&self) -> u64 {
        now_ms() - self.last_activity_ms
    }
}

/// RAII Drop: when the Connection goes out of scope, the fd is closed deterministically.
impl Drop for Connection {
    fn drop(&mut self) {
        self.shutdown();
        eprintln!(
            "logicodex: Connection fd={} closed (RAII) — service='{}', rx={}B tx={}B age={}ms",
            self.fd, self.service_name, self.bytes_received, self.bytes_sent, self.age_ms()
        );
    }
}

/// Connection error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnectionError {
    ConnectionClosed,
    ReadTimeout,
    WriteTimeout,
    BufferFull,
    Tainted,
}

impl std::fmt::Display for ConnectionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConnectionError::ConnectionClosed => write!(f, "Connection closed"),
            ConnectionError::ReadTimeout => write!(f, "Read timeout"),
            ConnectionError::WriteTimeout => write!(f, "Write timeout"),
            ConnectionError::BufferFull => write!(f, "Buffer full"),
            ConnectionError::Tainted => write!(f, "Connection tainted"),
        }
    }
}

impl std::error::Error for ConnectionError {}

// ─── Helper ───
/// Historical provenance: monotonic timestamp uses clock_gettime since the v1.37 implementation milestone.
fn now_ms() -> u64 {
    crate::os::syscall::clock_gettime_monotonic_ms()
}

/// Global connection statistics (for monitoring / .cap audit).
#[derive(Debug, Default)]
pub struct ConnectionStats {
    /// Total connections accepted
    pub total_accepted: u64,
    /// Total connections closed (RAII)
    pub total_closed: u64,
    /// Total connections terminated due to taint
    pub total_taint_closed: u64,
    /// Total connections terminated due to timeout
    pub total_timeout_closed: u64,
    /// Total bytes received
    pub total_bytes_received: u64,
    /// Total bytes sent
    pub total_bytes_sent: u64,
}
