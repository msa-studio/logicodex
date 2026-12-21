pub(in crate::codegen) const LINUX_X86_64_SYS_WRITE: u64 = 1;
pub(in crate::codegen) const LINUX_X86_64_SYS_RT_SIGPROCMASK: u64 = 14;
pub(in crate::codegen) const LINUX_X86_64_SYS_EXIT_GROUP: u64 = 231;
pub(in crate::codegen) const LINUX_SIG_BLOCK: u64 = 0;
pub(in crate::codegen) const LINUX_KERNEL_SIGSET_BYTES: u64 = 8;
/// Bit for SIGPIPE (signal 13) in the kernel sigset: `1 << (13 - 1)`.
pub(in crate::codegen) const LINUX_X86_64_SIGPIPE_MASK: u64 = 1 << 12;
