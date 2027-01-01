# O1 finding: access to hardware variables

Found by the implementation agent in card O1, before the table was finished (base
`af640b6`). Confirmed and extended by the reviewer on 2027-01-01. All of it is in
today's build, without `default<O2>`.

| # | Program | Result before the repair |
|---|---|---|
| 1 | `reg = 1; reg = 2; reg = 3;` and two reads, outside `HW_ZONE` | One write in the native object. The first read did not reach the device and gave 3 |
| 2 | `HARDWARE reg: U8`, also inside a zone | Each access had 64 bits, so a write changed the 7 bytes beside the register |
| 3 | `HARDWARE reg: [I64; 4]`, inside a zone | The accesses to elements were not volatile |
| 4 | `HARDWARE reg: R` (a struct) or `STR[8]` | The content of the register was used as an address, and the program wrote there |
| 5 | `match reg` with two tested arms | One read for each test, not one. Without a generic instance of its type: "name not found" (LDX-0122) |
| 6 | `swap(reg, v)` | Internal compiler error |

## Repair

1. An access to a hardware variable is volatile because of the variable, not
   because of the place in the source. It has the width of the type, and an
   alignment that the address really has.
2. The semantic gate accepts a hardware variable only inside `HW_ZONE`, as the
   dictionary describes the zone (LDX-0244).
3. Its type is an integer type or an array of integers (LDX-0243).
4. It can be read or assigned, or one element of it. It is not an `INOUT`
   argument, a view, an operand of `swap`, or a whole array (LDX-0245).
5. A `match` reads it once.

`tests/o1_hardware_access.rs` checks the accesses in the IR, the native object of
`tests/support/o1_hardware_access.ldx`, and each rejection. The reviewer also sent
that program through `opt -passes='default<O2>'`: all five accesses stay.

The language becomes stricter: programs of the kinds 1 and 4, which gave wrong
results, are now rejected. No example, library module or MOD-01 record uses a
hardware variable.
