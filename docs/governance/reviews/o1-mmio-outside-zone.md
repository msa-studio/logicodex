# O1 MMIO reproducer: hardware access outside `HW_ZONE`

This is the small program required by the O1 stop condition. It declares a
hardware register at address `4096`, writes `1`, `2`, and `3`, then reads it
twice, without an enclosing `HW_ZONE`.

On the unmodified build at the O1 base (`f838385`), object-only evidence showed:

- emitted `.ll`: `0` volatile instructions;
- native object: only one store, `movq $0x3,0x1000`;
- the first two device writes were removed and the second read was merged.

The corresponding control program inside `HW_ZONE` retained five volatile
instructions and all three stores/two loads. The raw comparison was captured
outside the repository during O1 triage; this file is the reproducible source
program only. It is not a compiler repair and does not activate O2.

The O1 work order requires this finding to receive its own PR before O1
continues. The bounded repair choice remains Owner-controlled: make every
access to a hardware-declared local volatile, or reject hardware access outside
`HW_ZONE`.
