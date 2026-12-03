// =========================================================================
// Tier 2: Service Topology Sharding
//
// "The Sharded Deterministic Reactor Manifesto"
//
// Extends CapabilityTopology (v1.32) with Service Graph + Shard Mapping.
// This is the foundation — all reactor sharding depends on this topology.
//
// Principles:
//   1. Shard Isolation: each CPU Core = one ReactorInstance + LocalPool
//   2. Affinity-Pinned: the compiler performs a static service → core mapping
//   3. Deterministic Budgeting: each shard has a memory quota
//   4. Cross-Shard = Door Only: SPSC Message Passing — forbidden by default
//
// Static Manifest (example):
//   shard WebShard { core: 0, services: [WebServer, ApiGateway], budget_mb: 256 }
//   shard MetricsShard { core: 1, services: [MetricsCollector], budget_mb: 64 }
//   door WebShard → MetricsShard { message_type: MetricPayload, capacity: 1024 }
// =========================================================================

use super::gate::GateRef;

use std::collections::HashMap;

// ─── ShardAssignment ───
/// One shard = one CPU core + one set of services + one memory budget.
#[derive(Debug, Clone)]
pub struct ShardAssignment {
    /// Shard ID (0, 1, 2, ...)
    pub shard_id: u32,
    /// CPU core that is pinned (static mapping by the compiler)
    pub core_id: u32,
    /// Names of the services in this shard
    pub services: Vec<String>,
    /// Memory budget in MB
    pub budget_mb: u32,
    /// Gates allowed in this shard
    pub gates: Vec<GateRef>,
}

impl ShardAssignment {
    /// Create a new assignment.
    pub fn new(shard_id: u32, core_id: u32, budget_mb: u32) -> Self {
        Self {
            shard_id,
            core_id,
            services: Vec::new(),
            budget_mb,
            gates: Vec::new(),
        }
    }

    /// Add a service to the shard.
    pub fn add_service(&mut self, name: impl Into<String>) {
        self.services.push(name.into());
    }

    /// Add a gate to the shard.
    pub fn add_gate(&mut self, gate: GateRef) {
        self.gates.push(gate);
    }

    /// Number of services in the shard.
    pub fn service_count(&self) -> usize {
        self.services.len()
    }

    /// Total estimated memory for these services (rough estimate).
    pub fn estimated_memory_mb(&self) -> u32 {
        // Rough: each service ~8MB base + connection buffer
        let base = self.services.len() as u32 * 8;
        base.min(self.budget_mb) // capped at budget
    }
}

// ─── ServiceNode ───
/// One node in the Service Graph.
#[derive(Debug, Clone)]
pub struct ServiceNode {
    /// Service name
    pub name: String,
    /// Port TCP/UDP
    pub port: u16,
    /// Gates that are required
    pub requires: Vec<GateRef>,
    /// Handler function name
    pub handler: String,
    /// Policy backpressure
    pub policy: String,
    /// Shard ID where the service is assigned (decided by the compiler)
    pub assigned_shard: Option<u32>,
}

impl ServiceNode {
    pub fn new(name: impl Into<String>, port: u16, handler: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            port,
            requires: Vec::new(),
            handler: handler.into(),
            policy: "Block".to_string(),
            assigned_shard: None,
        }
    }

    pub fn with_policy(mut self, policy: impl Into<String>) -> Self {
        self.policy = policy.into();
        self
    }

    pub fn with_gate(mut self, gate: GateRef) -> Self {
        self.requires.push(gate);
        self
    }

    pub fn assign_to(mut self, shard_id: u32) -> Self {
        self.assigned_shard = Some(shard_id);
        self
    }
}

// ─── CommEdge ───
/// Communication edge between two services.
/// Cross-shard ONLY through a Door (Message gate) — validated by the compiler.
#[derive(Debug, Clone)]
pub struct CommEdge {
    /// Source service
    pub from: String,
    /// Destination service
    pub to: String,
    /// Communication kind: Door (Message) = valid, Direct = invalid cross-shard
    pub comm_type: CommType,
    /// Message type (for Door)
    pub message_type: String,
    /// Buffer capacity (for Door)
    pub capacity: usize,
    /// Is this cross-shard?
    pub is_cross_shard: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommType {
    /// SPSC Door — valid for cross-shard
    Door,
    /// Direct call — valid ONLY within the same shard
    Direct,
}

impl CommEdge {
    /// Create a Door edge (cross-shard safe).
    pub fn door(
        from: impl Into<String>,
        to: impl Into<String>,
        message_type: impl Into<String>,
        capacity: usize,
    ) -> Self {
        Self {
            from: from.into(),
            to: to.into(),
            comm_type: CommType::Door,
            message_type: message_type.into(),
            capacity,
            is_cross_shard: false, // decided by the topology builder
        }
    }

    /// Create a Direct edge (intra-shard only).
    pub fn direct(from: impl Into<String>, to: impl Into<String>) -> Self {
        Self {
            from: from.into(),
            to: to.into(),
            comm_type: CommType::Direct,
            message_type: String::new(),
            capacity: 0,
            is_cross_shard: false,
        }
    }
}

// ─── ServiceGraph ───
/// Service graph — nodes = services, edges = communication.
#[derive(Debug, Default)]
pub struct ServiceGraph {
    nodes: HashMap<String, ServiceNode>,
    edges: Vec<CommEdge>,
}

impl ServiceGraph {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a service node.
    pub fn add_node(&mut self, node: ServiceNode) {
        self.nodes.insert(node.name.clone(), node);
    }

    /// Add a communication edge.
    pub fn add_edge(&mut self, edge: CommEdge) {
        self.edges.push(edge);
    }

    /// Get a node by name.
    pub fn get_node(&self, name: &str) -> Option<&ServiceNode> {
        self.nodes.get(name)
    }

    /// All edges that are cross-shard (Door only).
    pub fn cross_shard_edges(&self) -> Vec<&CommEdge> {
        self.edges
            .iter()
            .filter(|e| e.is_cross_shard && e.comm_type == CommType::Door)
            .collect()
    }

    /// Number of services.
    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    /// Number of edges.
    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }
}

// ─── ShardTopology ───
/// Complete topology: assignments + service graph + verification.
#[derive(Debug)]
pub struct ShardTopology {
    /// All shard assignments
    pub assignments: Vec<ShardAssignment>,
    /// Service graph (nodes + edges)
    pub service_graph: ServiceGraph,
    /// Cross-shard Door connections
    pub doors: Vec<DoorRef>,
}

/// Reference to a single Door (cross-shard SPSC channel).
#[derive(Debug, Clone)]
pub struct DoorRef {
    pub from_shard: u32,
    pub to_shard: u32,
    pub message_type: String,
    pub capacity: usize,
}

impl DoorRef {
    pub fn new(from: u32, to: u32, message_type: impl Into<String>, capacity: usize) -> Self {
        Self {
            from_shard: from,
            to_shard: to,
            message_type: message_type.into(),
            capacity,
        }
    }
}

/// Result of topology verification.
#[derive(Debug, Clone)]
pub struct ShardVerifyResult {
    pub valid: bool,
    pub violations: Vec<ShardViolation>,
    pub total_services: usize,
    pub total_shards: usize,
    pub cross_shard_doors: usize,
    pub total_budget_mb: u32,
    pub estimated_usage_mb: u32,
}

/// One violation in the topology.
#[derive(Debug, Clone)]
pub enum ShardViolation {
    /// Service is not assigned to any shard
    UnassignedService { service: String },
    /// Service is assigned to more than one shard
    DuplicateAssignment {
        service: String,
        shard_a: u32,
        shard_b: u32,
    },
    /// Cross-shard communication is not through a Door
    ForbiddenDirectCrossShard { from: String, to: String },
    /// Budget exceeds the limit
    BudgetOverflow {
        shard_id: u32,
        budget: u32,
        usage: u32,
    },
    /// Shard without services
    EmptyShard { shard_id: u32 },
    /// Core ID conflict (two shards pinned to the same core)
    CoreConflict {
        shard_a: u32,
        shard_b: u32,
        core_id: u32,
    },
}

impl ShardTopology {
    /// Empty topology.
    pub fn new() -> Self {
        Self {
            assignments: Vec::new(),
            service_graph: ServiceGraph::new(),
            doors: Vec::new(),
        }
    }

    /// Add a shard assignment.
    pub fn add_assignment(&mut self, assignment: ShardAssignment) {
        self.assignments.push(assignment);
    }

    /// Add a Door (cross-shard communication).
    pub fn add_door(&mut self, door: DoorRef) {
        self.doors.push(door);
    }

    /// Verify the topology — compile-time safety check.
    /// All of these checks are performed before codegen.
    pub fn verify(&self) -> ShardVerifyResult {
        let mut violations = Vec::new();

        // 1. Check that every service is assigned to exactly one shard
        let mut service_to_shard: HashMap<String, u32> = HashMap::new();
        for assignment in &self.assignments {
            for svc in &assignment.services {
                if let Some(existing) = service_to_shard.get(svc) {
                    violations.push(ShardViolation::DuplicateAssignment {
                        service: svc.clone(),
                        shard_a: *existing,
                        shard_b: assignment.shard_id,
                    });
                } else {
                    service_to_shard.insert(svc.clone(), assignment.shard_id);
                }
            }
        }

        // Check services in the graph that are not assigned
        for (name, node) in &self.service_graph.nodes {
            if !service_to_shard.contains_key(name) && node.assigned_shard.is_none() {
                violations.push(ShardViolation::UnassignedService {
                    service: name.clone(),
                });
            }
        }

        // 2. Check cross-shard edges — ONLY a Door is allowed
        for edge in &self.service_graph.edges {
            if edge.is_cross_shard && edge.comm_type != CommType::Door {
                violations.push(ShardViolation::ForbiddenDirectCrossShard {
                    from: edge.from.clone(),
                    to: edge.to.clone(),
                });
            }
        }

        // 3. Check that the budget is not exceeded
        let mut total_budget = 0;
        let mut total_usage = 0;
        for assignment in &self.assignments {
            total_budget += assignment.budget_mb;
            let usage = assignment.estimated_memory_mb();
            total_usage += usage;
            if usage > assignment.budget_mb {
                violations.push(ShardViolation::BudgetOverflow {
                    shard_id: assignment.shard_id,
                    budget: assignment.budget_mb,
                    usage,
                });
            }
        }

        // 4. Check empty shards
        for assignment in &self.assignments {
            if assignment.services.is_empty() {
                violations.push(ShardViolation::EmptyShard {
                    shard_id: assignment.shard_id,
                });
            }
        }

        // 5. Check core conflicts
        let mut core_map: HashMap<u32, u32> = HashMap::new(); // core_id → shard_id
        for assignment in &self.assignments {
            if let Some(existing_shard) = core_map.get(&assignment.core_id) {
                if *existing_shard != assignment.shard_id {
                    violations.push(ShardViolation::CoreConflict {
                        shard_a: *existing_shard,
                        shard_b: assignment.shard_id,
                        core_id: assignment.core_id,
                    });
                }
            } else {
                core_map.insert(assignment.core_id, assignment.shard_id);
            }
        }

        ShardVerifyResult {
            valid: violations.is_empty(),
            violations,
            total_services: self.service_graph.node_count(),
            total_shards: self.assignments.len(),
            cross_shard_doors: self.doors.len(),
            total_budget_mb: total_budget,
            estimated_usage_mb: total_usage,
        }
    }

    /// Serialize to JSON (for visualization / audit).
    pub fn to_manifest_json(&self) -> String {
        let mut lines = Vec::new();
        lines.push("{".to_string());

        // Shards
        lines.push("  \"shards\": [".to_string());
        for (i, a) in self.assignments.iter().enumerate() {
            let services = a
                .services
                .iter()
                .map(|s| format!("\"{}\"", s))
                .collect::<Vec<_>>()
                .join(", ");
            let gates = a
                .gates
                .iter()
                .map(|g| format!("\"{}\"", g.canonical()))
                .collect::<Vec<_>>()
                .join(", ");
            lines.push(format!(
                "    {{ \"shard_id\": {}, \"core_id\": {}, \"budget_mb\": {}, \"services\": [{}], \"gates\": [{}] }}{}",
                a.shard_id, a.core_id, a.budget_mb, services, gates,
                if i < self.assignments.len() - 1 { "," } else { "" }
            ));
        }
        lines.push("  ],".to_string());

        // Doors
        lines.push("  \"doors\": [".to_string());
        for (i, d) in self.doors.iter().enumerate() {
            lines.push(format!(
                "    {{ \"from_shard\": {}, \"to_shard\": {}, \"message_type\": \"{}\", \"capacity\": {} }}{}",
                d.from_shard, d.to_shard, d.message_type, d.capacity,
                if i < self.doors.len() - 1 { "," } else { "" }
            ));
        }
        lines.push("  ],".to_string());

        // Stats
        let result = self.verify();
        lines.push(format!("  \"stats\": {{"));
        lines.push(format!(
            "    \"total_services\": {},",
            result.total_services
        ));
        lines.push(format!("    \"total_shards\": {},", result.total_shards));
        lines.push(format!(
            "    \"cross_shard_doors\": {},",
            result.cross_shard_doors
        ));
        lines.push(format!(
            "    \"total_budget_mb\": {},",
            result.total_budget_mb
        ));
        lines.push(format!(
            "    \"estimated_usage_mb\": {},",
            result.estimated_usage_mb
        ));
        lines.push(format!("    \"valid\": {}", result.valid));
        lines.push("  }".to_string());
        lines.push("}".to_string());

        lines.join("\n")
    }

    /// Get an assignment by shard_id.
    pub fn get_shard(&self, shard_id: u32) -> Option<&ShardAssignment> {
        self.assignments.iter().find(|a| a.shard_id == shard_id)
    }

    /// Total budget of all shards.
    pub fn total_budget_mb(&self) -> u32 {
        self.assignments.iter().map(|a| a.budget_mb).sum()
    }
}
