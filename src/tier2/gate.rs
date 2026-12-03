// =========================================================================
// Tier 2: Gate / Door Capability System
//
// "The Gate decides WHO may talk, the Door decides HOW
//  they talk."
//
// Architecture:
//   Gate  = Compile-time contract (Type-Level). Defines identity,
//           privilege, and permission. Validated by the 2-Pass Engine.
//   Door  = Runtime transport (SPSC Ring Buffer or Function Pointer).
//           No validation needed — the Gate already proved it safe.
//
// The Three Gate Types (avoiding the ioctl/magic-number trap):
//   1. DirectCall  — Direct synchronous call. Inline-able. Math/crypto.
//   2. Message     — SPSC async. Lock-free queue. Sensor/telemetry/I/O.
//   3. Hardware    — Bare-metal register access. Exclusive to drivers.
//
// Zero Runtime Mediation: all Gate checks happen at compile time.
// If the program compiles successfully, it is already proven safe.
// =========================================================================

use std::fmt;

// ─── GateType ───
/// The three gate types that avoid the "mega gate" / ioctl trap.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum GateType {
    /// Direct Call Gate: extreme synchronous call — inline-able.
    /// Suited to math, cryptography, utility functions.
    /// The compiler will inline when inline_cost ≤ Small.
    DirectCall,
    /// Message Gate: SPSC asynchronous — lock-free queue.
    /// Tied to the Actor/Channel architecture.
    /// Suited to sensors, telemetry, network I/O.
    Message,
    /// Hardware/Unsafe Gate: exclusive to bare-metal.
    /// Requires access to physical registers / unsafe blocks.
    /// May only be used inside a HardwareZone.
    Hardware,
}

impl fmt::Display for GateType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GateType::DirectCall => write!(f, "DirectCall"),
            GateType::Message => write!(f, "Message"),
            GateType::Hardware => write!(f, "Hardware"),
        }
    }
}

// ─── GateRef ───
/// Reference to a single capability in the Gate system.
///
/// Format: "Domain.Operation" — example: "Storage.Baca", "Net.Send"
/// Domain = capability namespace (Storage, Net, UI, HW, DB, etc.)
/// Operation = specific action (Baca, Tulis, Raw, Papar, etc.)
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct GateRef {
    pub domain: String,
    pub operation: String,
    pub gate_type: GateType,
}

impl GateRef {
    /// Create a new GateRef.
    pub fn new(
        domain: impl Into<String>,
        operation: impl Into<String>,
        gate_type: GateType,
    ) -> Self {
        Self {
            domain: domain.into(),
            operation: operation.into(),
            gate_type,
        }
    }

    /// Parse from a string in the format "Domain.Operation[:Type]".
    /// Examples: "Storage.Baca", "Net.Raw:Message", "HW.GPIO:Hardware"
    pub fn parse(s: &str) -> Result<Self, GateParseError> {
        let parts: Vec<&str> = s.split(':').collect();
        let gate_type = if parts.len() == 2 {
            match parts[1] {
                "DirectCall" => GateType::DirectCall,
                "Message" => GateType::Message,
                "Hardware" => GateType::Hardware,
                other => return Err(GateParseError::UnknownGateType(other.to_string())),
            }
        } else {
            GateType::DirectCall // default
        };

        let domain_op: Vec<&str> = parts[0].split('.').collect();
        if domain_op.len() != 2 {
            return Err(GateParseError::InvalidFormat(s.to_string()));
        }

        Ok(Self {
            domain: domain_op[0].to_string(),
            operation: domain_op[1].to_string(),
            gate_type,
        })
    }

    /// Format as a canonical string.
    pub fn canonical(&self) -> String {
        format!("{}.{}", self.domain, self.operation)
    }

    /// Full format with GateType.
    pub fn full(&self) -> String {
        format!("{}.{}", self.domain, self.operation)
    }

    /// Check whether this gate refers to a hardware domain.
    pub fn is_hardware(&self) -> bool {
        matches!(self.gate_type, GateType::Hardware)
    }

    /// Check whether this gate can be inlined.
    pub fn is_inlineable(&self) -> bool {
        matches!(self.gate_type, GateType::DirectCall)
    }
}

impl fmt::Debug for GateRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Gate({}.{} / {})",
            self.domain, self.operation, self.gate_type
        )
    }
}

impl fmt::Display for GateRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.domain, self.operation)
    }
}

// ─── GateParseError ───
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GateParseError {
    InvalidFormat(String),
    UnknownGateType(String),
}

impl fmt::Display for GateParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GateParseError::InvalidFormat(s) => {
                write!(
                    f,
                    "Invalid gate format '{}' — expected 'Domain.Operation'",
                    s
                )
            }
            GateParseError::UnknownGateType(s) => {
                write!(
                    f,
                    "Unknown gate type '{}' — use DirectCall/Message/Hardware",
                    s
                )
            }
        }
    }
}

impl std::error::Error for GateParseError {}

// ─── GateContract ───
/// Gate contract declared by a single module/package.
/// Defines which gates the module PROVIDEs and REQUIREs.
#[derive(Debug, Clone)]
pub struct GateContract {
    /// Name of the module that declares this contract
    pub module_name: String,
    /// Gates provided by this module (others may use them)
    pub provides: Vec<GateRef>,
    /// Gates required by this module (a provider must exist)
    pub requires: Vec<GateRef>,
}

impl GateContract {
    /// Empty contract.
    pub fn new(module_name: impl Into<String>) -> Self {
        Self {
            module_name: module_name.into(),
            provides: Vec::new(),
            requires: Vec::new(),
        }
    }

    /// Add a provided gate.
    pub fn provide(&mut self, gate: GateRef) {
        self.provides.push(gate);
    }

    /// Add a required gate.
    pub fn require(&mut self, gate: GateRef) {
        self.requires.push(gate);
    }

    /// Check whether this module provides a given gate.
    pub fn provides_gate(&self, gate: &GateRef) -> bool {
        self.provides
            .iter()
            .any(|g| g.domain == gate.domain && g.operation == gate.operation)
    }

    /// Check whether this module requires a given gate.
    pub fn requires_gate(&self, gate: &GateRef) -> bool {
        self.requires
            .iter()
            .any(|g| g.domain == gate.domain && g.operation == gate.operation)
    }
}

// ─── GateDomain ───
/// Standard gate domains in the Logicodex ecosystem.
/// This is the "vocabulary" of available capabilities.
pub struct GateDomain;

impl GateDomain {
    /// Storage — file / storage operations
    pub fn storage_read() -> GateRef {
        GateRef::new("Storage", "Baca", GateType::DirectCall)
    }
    pub fn storage_write() -> GateRef {
        GateRef::new("Storage", "Tulis", GateType::DirectCall)
    }
    pub fn storage_delete() -> GateRef {
        GateRef::new("Storage", "Padam", GateType::DirectCall)
    }

    /// Net — network operations
    pub fn net_send() -> GateRef {
        GateRef::new("Net", "Send", GateType::Message)
    }
    pub fn net_recv() -> GateRef {
        GateRef::new("Net", "Recv", GateType::Message)
    }
    pub fn net_raw() -> GateRef {
        GateRef::new("Net", "Raw", GateType::Hardware)
    }

    /// UI — user interface
    pub fn ui_display() -> GateRef {
        GateRef::new("UI", "Papar", GateType::DirectCall)
    }
    pub fn ui_input() -> GateRef {
        GateRef::new("UI", "Input", GateType::Message)
    }

    /// HW — hardware / bare-metal
    pub fn hw_gpio() -> GateRef {
        GateRef::new("HW", "GPIO", GateType::Hardware)
    }
    pub fn hw_timer() -> GateRef {
        GateRef::new("HW", "Timer", GateType::Hardware)
    }
    pub fn hw_dma() -> GateRef {
        GateRef::new("HW", "DMA", GateType::Hardware)
    }

    /// Audio — audio processing
    pub fn audio_play() -> GateRef {
        GateRef::new("Audio", "Main", GateType::Message)
    }
    pub fn audio_record() -> GateRef {
        GateRef::new("Audio", "Rakam", GateType::Message)
    }

    /// Crypto — cryptography (always DirectCall, inline-able)
    pub fn crypto_hash() -> GateRef {
        GateRef::new("Crypto", "Hash", GateType::DirectCall)
    }
    pub fn crypto_encrypt() -> GateRef {
        GateRef::new("Crypto", "Encrypt", GateType::DirectCall)
    }
}

// ─── All domains as a vec (for the validator, documentation) ───
pub fn all_standard_domains() -> Vec<(String, Vec<GateRef>)> {
    vec![
        (
            "Storage".to_string(),
            vec![
                GateDomain::storage_read(),
                GateDomain::storage_write(),
                GateDomain::storage_delete(),
            ],
        ),
        (
            "Net".to_string(),
            vec![
                GateDomain::net_send(),
                GateDomain::net_recv(),
                GateDomain::net_raw(),
            ],
        ),
        (
            "UI".to_string(),
            vec![GateDomain::ui_display(), GateDomain::ui_input()],
        ),
        (
            "HW".to_string(),
            vec![
                GateDomain::hw_gpio(),
                GateDomain::hw_timer(),
                GateDomain::hw_dma(),
            ],
        ),
        (
            "Audio".to_string(),
            vec![GateDomain::audio_play(), GateDomain::audio_record()],
        ),
        (
            "Crypto".to_string(),
            vec![GateDomain::crypto_hash(), GateDomain::crypto_encrypt()],
        ),
    ]
}
