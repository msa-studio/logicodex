// =========================================================================
// Network Reactor: Shard-Local Memory Pool
//
// Each shard has its own memory pool — no sharing.
// Budget tracking: acquire() fails if the quota is exceeded.
// Zero-Sharing: no GlobalAllocator, no lock, no contention.
//
// Budget unit: bytes (for precision), quota decided by the compiler
// through ShardAssignment::budget_mb.
// =========================================================================

/// Local memory pool for one shard.
/// Not shared — every shard instance has its own pool.
pub struct ShardLocalPool {
    /// Total budget in bytes (decided by the compiler)
    budget_total: usize,
    /// Amount already used
    budget_used: usize,
    /// Number of active allocations
    active_allocs: usize,
    /// Number of failed allocations (since start)
    failed_allocs: u64,
    /// Number of successful allocations (since start)
    successful_allocs: u64,
}

/// Memory allocation error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BudgetError {
    /// Budget exceeded — allocation rejected
    BudgetExceeded { requested: usize, available: usize, total: usize },
    /// Requested size = 0 (invalid)
    ZeroSize,
    /// Pool is already closed
    PoolClosed,
}

impl std::fmt::Display for BudgetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BudgetError::BudgetExceeded { requested, available, total } => {
                write!(f, "Budget exceeded: requested {}B, available {}B / {}B", requested, available, total)
            }
            BudgetError::ZeroSize => write!(f, "Cannot allocate 0 bytes"),
            BudgetError::PoolClosed => write!(f, "Pool is closed"),
        }
    }
}

impl std::error::Error for BudgetError {}

/// Acquire decision — success or failure.
pub struct AcquireResult {
    pub size: usize,
    pub remaining: usize,
}

impl ShardLocalPool {
    /// Create a new pool with a budget in bytes.
    pub fn new(budget_bytes: usize) -> Self {
        Self {
            budget_total: budget_bytes,
            budget_used: 0,
            active_allocs: 0,
            failed_allocs: 0,
            successful_allocs: 0,
        }
    }

    /// Create a pool with a budget in MB (convenience).
    pub fn with_mb(budget_mb: u32) -> Self {
        Self::new((budget_mb as usize) * 1024 * 1024)
    }

    /// Try to allocate memory from the pool.
    /// Returns AcquireResult on success, BudgetError on failure.
    pub fn acquire(&mut self, size: usize) -> Result<AcquireResult, BudgetError> {
        if size == 0 {
            return Err(BudgetError::ZeroSize);
        }

        let available = self.budget_total - self.budget_used;
        if size > available {
            self.failed_allocs += 1;
            return Err(BudgetError::BudgetExceeded {
                requested: size,
                available,
                total: self.budget_total,
            });
        }

        self.budget_used += size;
        self.active_allocs += 1;
        self.successful_allocs += 1;

        Ok(AcquireResult {
            size,
            remaining: self.budget_total - self.budget_used,
        })
    }

    /// Return memory to the pool.
    pub fn release(&mut self, size: usize) {
        self.budget_used = self.budget_used.saturating_sub(size);
        self.active_allocs = self.active_allocs.saturating_sub(1);
    }

    /// Memory available (bytes).
    pub fn available(&self) -> usize {
        self.budget_total - self.budget_used
    }

    /// Memory used (bytes).
    pub fn used(&self) -> usize {
        self.budget_used
    }

    /// Total budget (bytes).
    pub fn total(&self) -> usize {
        self.budget_total
    }

    /// Usage as a ratio (0.0 - 1.0).
    pub fn utilization(&self) -> f64 {
        if self.budget_total == 0 {
            0.0
        } else {
            self.budget_used as f64 / self.budget_total as f64
        }
    }

    /// Number of active allocations.
    pub fn active_allocs(&self) -> usize {
        self.active_allocs
    }

    /// Pool statistics.
    pub fn stats(&self) -> PoolStats {
        PoolStats {
            total_bytes: self.budget_total,
            used_bytes: self.budget_used,
            available_bytes: self.available(),
            active_allocs: self.active_allocs,
            successful_allocs: self.successful_allocs,
            failed_allocs: self.failed_allocs,
            utilization: self.utilization(),
        }
    }
}

/// Pool statistics.
#[derive(Debug, Clone)]
pub struct PoolStats {
    pub total_bytes: usize,
    pub used_bytes: usize,
    pub available_bytes: usize,
    pub active_allocs: usize,
    pub successful_allocs: u64,
    pub failed_allocs: u64,
    pub utilization: f64,
}
