// =========================================================================
// Network Reactor: Service Manifest + Registry
//
// Services are declared declaratively in Logicodex source code:
//
//   service WebServer {
//       port: 443,
//       requires: Net.Admin,
//       handler: WebHandler,
//       policy: Block,
//   }
//
// The compiler will:
//   1. Register the service in the ServiceRegistry
//   2. Verify that the requires gate exists in the CapabilityTopology
//   3. Generate a Service record in the .cap file
//   4. The compiler rejects services with an invalid gate / duplicate port
//
// No manual bind(), listen(), accept(). Everything is handled by the
// Reactor based on the manifest.
// =========================================================================

use super::policy::{BackpressurePolicy, PolicyConfig};
use crate::tier2::gate::GateRef;
use std::collections::HashMap;

/// Manifest of one network service.
/// Declared by the programmer in .ldx code
#[derive(Debug, Clone)]
pub struct Service {
    /// Service name (unique within one program)
    pub name: String,
    /// Port TCP/UDP
    pub port: u16,
    /// Gate required by this service (verified by the CapabilityTopology)
    pub requires_gate: Option<GateRef>,
    /// Name of the handler function/actor
    pub handler: String,
    /// Backpressure policy
    pub policy: BackpressurePolicy,
    /// Full policy configuration
    pub policy_config: PolicyConfig,
    /// Whether the service is active
    pub enabled: bool,
}

impl Service {
    /// Create a new service.
    pub fn new(
        name: impl Into<String>,
        port: u16,
        handler: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            port,
            requires_gate: None,
            handler: handler.into(),
            policy: BackpressurePolicy::default(),
            policy_config: PolicyConfig::default(),
            enabled: true,
        }
    }

    /// Set the required gate.
    pub fn with_gate(mut self, gate: GateRef) -> Self {
        self.requires_gate = Some(gate);
        self
    }

    /// Set the backpressure policy.
    pub fn with_policy(mut self, policy: BackpressurePolicy) -> Self {
        self.policy = policy;
        self
    }

    /// Set the policy configuration.
    pub fn with_config(mut self, config: PolicyConfig) -> Self {
        self.policy_config = config;
        self
    }

    /// Format as a service manifest (for the .cap file).
    pub fn to_manifest(&self) -> Vec<String> {
        let mut lines = Vec::new();
        lines.push(format!("service {} {{", self.name));
        lines.push(format!("    port: {},", self.port));
        if let Some(gate) = &self.requires_gate {
            lines.push(format!("    requires: {},", gate.full()));
        }
        lines.push(format!("    handler: {},", self.handler));
        lines.push(format!("    policy: {},", self.policy.as_str()));
        lines.push(format!("    max_buffer: {},", self.policy_config.max_buffer_size));
        lines.push(format!("    max_connections: {},", self.policy_config.max_connections));
        lines.push("}".to_string());
        lines
    }

    /// Check whether this service uses a raw / sensitive port.
    pub fn is_sensitive(&self) -> bool {
        self.port < 1024 // well-known ports
    }
}

// ─── ServiceRegistry ───
/// Registration of all services in one program.
/// Built during Pass 1 and verified during Pass 2.
#[derive(Debug, Default)]
pub struct ServiceRegistry {
    /// All services: name → Service
    services: HashMap<String, Service>,
    /// Port → service name (avoid duplicate ports)
    port_map: HashMap<u16, String>,
    /// Services by state
    enabled_services: Vec<String>,
}

impl ServiceRegistry {
    /// Empty registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Register one service.
    /// Returns an error if the name or port is already in use.
    pub fn register(&mut self, service: Service) -> Result<(), ServiceRegistryError> {
        // Check for a duplicate name
        if self.services.contains_key(&service.name) {
            return Err(ServiceRegistryError::DuplicateName(service.name.clone()));
        }

        // Check duplicate port
        if let Some(existing) = self.port_map.get(&service.port) {
            return Err(ServiceRegistryError::DuplicatePort {
                port: service.port,
                existing: existing.clone(),
                new_service: service.name.clone(),
            });
        }

        let name = service.name.clone();
        let enabled = service.enabled;

        self.port_map.insert(service.port, name.clone());
        self.services.insert(name.clone(), service);

        if enabled {
            self.enabled_services.push(name);
        }

        Ok(())
    }

    /// Find a service by name.
    pub fn get(&self, name: &str) -> Option<&Service> {
        self.services.get(name)
    }

    /// Find a service by port.
    pub fn by_port(&self, port: u16) -> Option<&Service> {
        self.port_map.get(&port).and_then(|name| self.services.get(name))
    }

    /// Check whether the service name exists.
    pub fn has_service(&self, name: &str) -> bool {
        self.services.contains_key(name)
    }

    /// Check whether the port is already in use.
    pub fn has_port(&self, port: u16) -> bool {
        self.port_map.contains_key(&port)
    }

    /// Number of services.
    pub fn len(&self) -> usize {
        self.services.len()
    }

    /// All service names.
    pub fn service_names(&self) -> Vec<String> {
        self.services.keys().cloned().collect()
    }

    /// Active services.
    pub fn enabled_names(&self) -> &[String] {
        &self.enabled_services
    }

    /// All registered ports.
    pub fn ports(&self) -> Vec<u16> {
        self.port_map.keys().cloned().collect()
    }

    /// Serialize all services to the manifest format (for .cap).
    pub fn serialize_manifests(&self) -> Vec<String> {
        let mut lines = Vec::new();
        lines.push("## SERVICES".to_string());
        for service in self.services.values() {
            lines.extend(service.to_manifest());
            lines.push(String::new());
        }
        lines
    }

    /// Verify: every requires_gate must exist in the CapabilityTopology.
    /// This is called during Pass 2.
    pub fn verify_gates(&self, available_gates: &[String]) -> Vec<GateVerificationError> {
        let mut errors = Vec::new();
        for service in self.services.values() {
            if let Some(gate) = &service.requires_gate {
                let gate_key = gate.canonical();
                if !available_gates.contains(&gate_key) {
                    errors.push(GateVerificationError {
                        service_name: service.name.clone(),
                        missing_gate: gate_key,
                    });
                }
            }
        }
        errors
    }

    /// Registry statistics.
    pub fn stats(&self) -> ServiceRegistryStats {
        let total = self.services.len();
        let sensitive = self.services.values().filter(|s| s.is_sensitive()).count();
        let with_gate = self.services.values().filter(|s| s.requires_gate.is_some()).count();

        ServiceRegistryStats {
            total_services: total,
            enabled_services: self.enabled_services.len(),
            sensitive_ports: sensitive,
            gated_services: with_gate,
            ports_used: self.port_map.len(),
        }
    }
}

/// ServiceRegistry statistics.
#[derive(Debug, Clone)]
pub struct ServiceRegistryStats {
    pub total_services: usize,
    pub enabled_services: usize,
    pub sensitive_ports: usize,
    pub gated_services: usize,
    pub ports_used: usize,
}

/// Service registration error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServiceRegistryError {
    DuplicateName(String),
    DuplicatePort { port: u16, existing: String, new_service: String },
}

impl std::fmt::Display for ServiceRegistryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ServiceRegistryError::DuplicateName(name) => {
                write!(f, "Service '{}' is already registered", name)
            }
            ServiceRegistryError::DuplicatePort { port, existing, new_service } => {
                write!(f, "Port {} is already used by '{}' — attempted registration by '{}'", port, existing, new_service)
            }
        }
    }
}

impl std::error::Error for ServiceRegistryError {}

/// Gate verification error.
#[derive(Debug, Clone)]
pub struct GateVerificationError {
    pub service_name: String,
    pub missing_gate: String,
}
