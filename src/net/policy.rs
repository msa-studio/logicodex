// =========================================================================
// Network Reactor: Backpressure Policies
//
// Backpressure policy that decides the action when the service
// buffer is full. This is a Phase 2 capability built in from the
// start for easy integration.
//
// Policy:
//   Block     — Block data intake until the buffer is empty
//   DropOldest — Drop the oldest data, continue
//   Error     — Return an error to the sender
// =========================================================================

use super::connection::TaintState;

/// Backpressure policy for one service.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackpressurePolicy {
    /// Block — wait until the buffer has room
    /// Avoids data loss but adds latency
    Block,
    /// Drop the oldest data — continue the operation
    /// Suited to real-time streaming (sensor data)
    DropOldest,
    /// Return an error — the sender must retry
    /// Suited to protocols that support retry
    Error,
}

impl Default for BackpressurePolicy {
    fn default() -> Self {
        BackpressurePolicy::Block // safest
    }
}

impl BackpressurePolicy {
    /// Parse from a string.
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "Block" | "block" | "Blok" => Some(BackpressurePolicy::Block),
            "DropOldest" | "drop_oldest" | "BuangLama" => Some(BackpressurePolicy::DropOldest),
            "Error" | "error" | "Ralat" => Some(BackpressurePolicy::Error),
            _ => None,
        }
    }

    /// Format sebagai string.
    pub fn as_str(&self) -> &'static str {
        match self {
            BackpressurePolicy::Block => "Block",
            BackpressurePolicy::DropOldest => "DropOldest",
            BackpressurePolicy::Error => "Error",
        }
    }

    /// What is the action when the buffer is full?
    /// Returns the BackpressureDecision.
    pub fn apply(&self, taint: TaintState) -> BackpressureDecision {
        match self {
            BackpressurePolicy::Block => BackpressureDecision::Wait,
            BackpressurePolicy::DropOldest => BackpressureDecision::Drop,
            BackpressurePolicy::Error => {
                // If the connection is already Suspicious, close it immediately
                if taint == TaintState::Suspicious {
                    BackpressureDecision::Close
                } else {
                    BackpressureDecision::Reject
                }
            }
        }
    }
}

/// Decision from applying the backpressure policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackpressureDecision {
    /// Wait until the buffer is empty
    Wait,
    /// Drop the oldest data
    Drop,
    /// Reject with an error
    Reject,
    /// Close the connection immediately
    Close,
    /// Continue — the buffer still has room
    Proceed,
}

/// Policy configuration for one service.
#[derive(Debug, Clone)]
pub struct PolicyConfig {
    /// Backpressure policy
    pub backpressure: BackpressurePolicy,
    /// Maximum buffer size (bytes)
    pub max_buffer_size: usize,
    /// Read timeout (ms)
    pub read_timeout_ms: u64,
    /// Write timeout (ms)
    pub write_timeout_ms: u64,
    /// Maximum concurrent connections
    pub max_connections: usize,
}

impl Default for PolicyConfig {
    fn default() -> Self {
        Self {
            backpressure: BackpressurePolicy::Block,
            max_buffer_size: 64 * 1024,       // 64KB
            read_timeout_ms: 30_000,            // 30s
            write_timeout_ms: 30_000,           // 30s
            max_connections: 1024,
        }
    }
}

impl PolicyConfig {
    /// Configuration for a high-performance service (game server, etc.)
    pub fn high_throughput() -> Self {
        Self {
            backpressure: BackpressurePolicy::DropOldest,
            max_buffer_size: 256 * 1024,        // 256KB
            read_timeout_ms: 5_000,             // 5s
            write_timeout_ms: 5_000,
            max_connections: 4096,
        }
    }

    /// Configuration for a critical service (banking, control systems)
    pub fn critical() -> Self {
        Self {
            backpressure: BackpressurePolicy::Error,
            max_buffer_size: 16 * 1024,         // 16KB
            read_timeout_ms: 10_000,            // 10s
            write_timeout_ms: 10_000,
            max_connections: 256,
        }
    }
}
