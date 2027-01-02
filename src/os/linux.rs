// =========================================================================
// Project: Logicodex Language Engine
// Pipeline: single HIR compilation engine (.ldx -> AST -> HIR -> LLVM)
// Architect & Creator: Mohamad Supardi Abdul (mymsastudio@gmail.com)
// Copyright (c) 2026. All Rights Reserved.
// Licensed under permissive dual-license: MIT & Apache License 2.0
// =========================================================================
pub fn runtime_assembly() -> &'static str {
    r#"
    .text
    .global logicodex_print_i64
    .type logicodex_print_i64, @function
logicodex_print_i64:
    push %rbp
    mov %rsp, %rbp
    sub $64, %rsp
    mov %rdi, %rax
    lea -2(%rbp), %rsi
    movb $10, (%rsi)
    mov $1, %rcx
    cmp $0, %rax
    jne .Lconvert
    movb $48, -3(%rbp)
    lea -3(%rbp), %rsi
    mov $2, %rdx
    jmp .Lwrite
.Lconvert:
    mov $0, %r8
    cmp $0, %rax
    jge .Ldigits
    neg %rax
    mov $1, %r8
.Ldigits:
    mov $10, %r9
.Lloop:
    xor %rdx, %rdx
    div %r9
    add $48, %dl
    dec %rsi
    mov %dl, (%rsi)
    inc %rcx
    cmp $0, %rax
    jne .Lloop
    cmp $0, %r8
    je .Lprepare
    dec %rsi
    movb $45, (%rsi)
    inc %rcx
.Lprepare:
    mov %rcx, %rdx
.Lwrite:
    mov $1, %rax
    mov $1, %rdi
    syscall
    leave
    ret

    .global logicodex_print_u64
    .type logicodex_print_u64, @function
logicodex_print_u64:
    push %rbp
    mov %rsp, %rbp
    sub $64, %rsp
    mov %rdi, %rax
    lea -2(%rbp), %rsi
    movb $10, (%rsi)
    mov $1, %rcx
    mov $0, %r8
    jmp .Ldigits

    # ---------------------------------------------------------------------
    # logicodex_yield() -> i64
    # Cooperative yield via the sched_yield(2) syscall (x86_64 nr = 24).
    # Takes no arguments; always returns 0.
    # ---------------------------------------------------------------------
    .global logicodex_yield
    .type logicodex_yield, @function
logicodex_yield:
    mov $24, %rax          # sched_yield
    syscall
    xor %rax, %rax         # return 0
    ret

    # ---------------------------------------------------------------------
    # logicodex_sleep(ms: i64) -> i64
    # Sleep for `ms` milliseconds via nanosleep(2) (x86_64 nr = 35).
    # Builds a `struct timespec { i64 tv_sec; i64 tv_nsec; }` on the stack:
    #   tv_sec  = ms / 1000
    #   tv_nsec = (ms % 1000) * 1_000_000
    # Always returns 0 (interrupted sleeps are not resumed in this phase).
    # ---------------------------------------------------------------------
    .global logicodex_sleep
    .type logicodex_sleep, @function
logicodex_sleep:
    push %rbp
    mov %rsp, %rbp
    sub $16, %rsp          # room for timespec (16 bytes)
    mov %rdi, %rax         # rax = ms
    cqo                    # sign-extend rax into rdx:rax
    mov $1000, %rcx
    idiv %rcx             # rax = ms/1000 (sec), rdx = ms%1000 (rem ms)
    mov %rax, -16(%rbp)    # tv_sec
    mov %rdx, %rax         # rax = remainder ms
    mov $1000000, %rcx
    imul %rcx, %rax        # rax = rem_ms * 1_000_000 (nsec)
    mov %rax, -8(%rbp)     # tv_nsec
    lea -16(%rbp), %rdi    # rdi = &timespec
    xor %rsi, %rsi         # rsi = NULL (no remainder out)
    mov $35, %rax          # nanosleep
    syscall
    xor %rax, %rax         # return 0
    leave
    ret

    # ---------------------------------------------------------------------
    # A full stack ends the program with error 1009 (F-09), not with a bare
    # signal 11. This runs before `main`: it gives the handler a stack of its
    # own, because the normal one is full at that moment. An actor does the
    # same for its thread in runtime_actor.c.
    # ---------------------------------------------------------------------
    .section .init_array,"aw"
    .balign 8
    .quad .Lstack_guard
    .text
.Lstack_guard:
    sub $56, %rsp
    lea .Lstack_spare(%rip), %rax
    mov %rax, (%rsp)          # ss_sp
    movq $0, 8(%rsp)          # ss_flags
    movq $65536, 16(%rsp)     # ss_size
    mov %rsp, %rdi
    xor %esi, %esi
    mov $131, %eax            # sigaltstack
    syscall
    lea .Lstack_fault(%rip), %rax
    mov %rax, (%rsp)          # handler
    movq $0x0c000004, 8(%rsp) # SA_ONSTACK | SA_RESTORER | SA_SIGINFO
    lea .Lstack_return(%rip), %rax
    mov %rax, 16(%rsp)        # restorer
    movq $0, 24(%rsp)         # mask
    mov $11, %edi
    mov %rsp, %rsi
    xor %edx, %edx
    mov $8, %r10d
    mov $13, %eax             # rt_sigaction
    syscall
    add $56, %rsp
    ret
.Lstack_return:
    mov $15, %eax             # rt_sigreturn
    syscall
    # rsi: siginfo, rdx: ucontext. The stack is full when the kernel refused an
    # address within one page of the stack pointer.
.Lstack_fault:
    mov 8(%rsi), %eax         # si_code: 1 not mapped, 2 no access
    dec %eax
    cmp $1, %eax
    ja .Lother_fault
    mov 16(%rsi), %rax        # si_addr
    sub 160(%rdx), %rax       # saved rsp
    add $4096, %rax
    cmp $8192, %rax
    ja .Lother_fault
    mov $1, %eax              # write
    mov $2, %edi
    lea .Lstack_record(%rip), %rsi
    mov $18, %edx
    syscall
    mov $70, %edi
    mov $231, %eax            # exit_group
    syscall
.Lother_fault:                # every other cause ends with signal 11, as before
    sub $40, %rsp
    movq $0, (%rsp)           # the default action
    movq $0x04000000, 8(%rsp) # SA_RESTORER
    lea .Lstack_return(%rip), %rax
    mov %rax, 16(%rsp)
    movq $0, 24(%rsp)
    mov $11, %edi
    mov %rsp, %rsi
    xor %edx, %edx
    mov $8, %r10d
    mov $13, %eax             # rt_sigaction
    syscall
    mov $39, %eax             # getpid
    syscall
    mov %eax, %edi
    mov $11, %esi
    mov $62, %eax             # kill: waits until this handler returns
    syscall
    add $40, %rsp
    ret
    .section .rodata
.Lstack_record:
    .ascii "logicodex-rt:1009\n"
    .local .Lstack_spare
    .comm .Lstack_spare,65536,16

    # Without this note the linker gives the whole program an executable stack.
    .section .note.GNU-stack,"",@progbits
"#
}
