//! Memory integrity and physical-access plans, hardware zones and volatile MMIO emission for freestanding builds. Extend with new hardening policies.
use super::*;

#[derive(Debug, Clone)]
pub struct MemoryIntegrityPlan {
    pub golden_hash_symbol: &'static str,
    pub text_segment_symbol: &'static str,
    pub uses_sha_aes_intrinsics: bool,
    pub panic_strategy: &'static str,
}

impl MemoryIntegrityPlan {
    pub fn hardened_default() -> Self {
        Self {
            golden_hash_symbol: "__logicodex_golden_text_hash",
            text_segment_symbol: "__logicodex_text_segment_bounds",
            uses_sha_aes_intrinsics: true,
            panic_strategy: "clear_sensitive_registers_and_target_specific_fail_stop",
        }
    }
}

#[derive(Debug, Clone)]
pub struct PhysicalMemoryAccessPlan {
    pub raw_pointer_type: &'static str,
    pub vga_text_buffer: u64,
    pub serial_uart_port: u16,
    pub requires_unsafe_backend_gate: bool,
}

impl PhysicalMemoryAccessPlan {
    pub fn freestanding_default() -> Self {
        Self {
            raw_pointer_type: "*int",
            vga_text_buffer: 0xB8000,
            serial_uart_port: 0x3F8,
            requires_unsafe_backend_gate: true,
        }
    }
}

impl<'ctx> LlvmCompiler<'ctx> {
    /// emit a hardware (MMIO) zone. Increments the zone depth so
    /// that memory operations inside the body are emitted as *volatile*
    /// (the optimizer must not elide or reorder MMIO accesses).
    pub(super) fn emit_hardware_zone(
        &mut self,
        block: &crate::hir::HirBlock,
        func: FunctionValue<'ctx>,
    ) -> Result<()> {
        self.hw_zone_depth += 1;
        let r = self.emit_hir_block(block, func);
        self.hw_zone_depth -= 1;
        r
    }

    /// The alignment of one access of `ty` to the hardware variable `place`, or
    /// to an element of it; `None` for every other place. A hardware access is
    /// volatile wherever it stands: the device sees each one.
    pub(super) fn hardware_alignment(
        &self,
        place: &crate::hir::HirExpr,
        ty: inkwell::types::IntType<'ctx>,
    ) -> Option<u32> {
        let crate::hir::HirExprKind::Local(local) = &place.kind else {
            return None;
        };
        let address = *self.hw_decl_addrs.get(&local.0)?;
        let bytes = ty.get_bit_width() / 8;
        // The address may be odd; an alignment that it does not have is a lie.
        Some(bytes.min(1 << address.trailing_zeros().min(3)))
    }

    /// volatile store for MMIO.
    pub(super) fn emit_mmio_volatile_write(
        &self,
        ptr: PointerValue<'ctx>,
        val: BasicValueEnum<'ctx>,
        align: Option<u32>,
    ) -> Result<()> {
        let store = self
            .builder
            .build_store(ptr, val)
            .context("mmio volatile store")?;
        store
            .set_volatile(true)
            .map_err(|_| anyhow!("failed to set store volatile"))?;
        if let Some(align) = align {
            store
                .set_alignment(align)
                .map_err(|_| anyhow!("failed to set store alignment"))?;
        }
        Ok(())
    }

    /// volatile load for MMIO.
    pub(super) fn emit_mmio_volatile_read(
        &self,
        ty: BasicTypeEnum<'ctx>,
        ptr: PointerValue<'ctx>,
        name: &str,
        align: Option<u32>,
    ) -> Result<BasicValueEnum<'ctx>> {
        let val = self
            .builder
            .build_load(ty, ptr, name)
            .context("mmio volatile load")?;
        let load = val
            .as_instruction_value()
            .ok_or_else(|| anyhow!("load produced no instruction"))?;
        load.set_volatile(true)
            .map_err(|_| anyhow!("failed to set load volatile"))?;
        if let Some(align) = align {
            load.set_alignment(align)
                .map_err(|_| anyhow!("failed to set load alignment"))?;
        }
        Ok(val)
    }
}
