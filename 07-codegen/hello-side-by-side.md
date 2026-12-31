# `hello.s` Next to the Real Program

## Links
- Up: [[07-codegen/README]]
- Related: [[07-codegen/strings-and-the-heap]] [[07-codegen/riscv-references]] [[07-codegen/what-is-in-the-executable]] [[07-codegen/variables-and-control-flow]]
- Down: —

```lox
print "hello" + "!";
```

On the left is what `codegen.rs` wrote. On the right is what is in the finished program, after the assembler
and the linker. **34 lines became 40 instructions.**

> Taken from `hello.s` and `hello.elf` on 2026-12-30. The addresses change whenever the runtime changes, so
> yours may differ.

---

## How to Read It

- **An empty left side** means the line above needed more than one instruction.
- **`c.` means compressed:** the instruction takes 2 bytes instead of 4. The assembler picks it whenever it
  can. 22 of the 40 are compressed, so the code is 116 bytes instead of 160.
- **Constants look different.** `0x32` is 50. The disassembler mixes hexadecimal and decimal.

---

## Setting Up

```
hello.s                           address  encoding  what the processor gets
────────────────────────────────────────────────────────────────────────────────
lox_main:
    addi sp, sp, -48              103b8    7179      c.addi16sp  sp,-48
    sd ra, 24(sp)                 103ba    ec06      c.sdsp      ra,24(sp)
    sd s1, 32(sp)                 103bc    f026      c.sdsp      s1,32(sp)
    li s1, 0x7ffc000000000000     103be    6489      c.lui       s1,0x2
                                  103c0    34fd      c.addiw     s1,-1
                                  103c2    14ca      c.slli      s1,0x32
.Lb0:
```

`li` became three instructions, because a 64-bit constant doesn't fit in one. They build it step by step:
`0x2000`, then `0x1fff`, then shifted left by 50.

## `v0 = const "hello"`

```
hello.s                           address  encoding  what the processor gets
────────────────────────────────────────────────────────────────────────────────
    la t0, .Lstring_0             103c4    00004297  auipc       t0,0x4
                                  103c8    57c28293  addi        t0,t0,1404
    li t1, 0xfffc000000000000     103cc    fff0031b  addiw       t1,zero,-1
                                  103d0    134a      c.slli      t1,0x32
    or t0, t0, t1                 103d2    0062e2b3  or          t0,t0,t1
    sd t0, 0(sp)                  103d6    e016      c.sdsp      t0,0(sp)
```

`la` became two instructions that measure from where the program is now (`auipc` adds to the current address):

`0x103c4 + 0x4000 + 1404 = 0x14940`, the address of `"hello"`.

This `li` needs only two instructions. The constant is all ones followed by 50 zeros, so −1 shifted left by 50
gives it directly.

## `v1 = const "!"`

```
hello.s                           address  encoding  what the processor gets
────────────────────────────────────────────────────────────────────────────────
    la t0, .Lstring_1             103d8    00004297  auipc       t0,0x4
                                  103dc    57828293  addi        t0,t0,1400
    li t1, 0xfffc000000000000     103e0    fff0031b  addiw       t1,zero,-1
                                  103e4    134a      c.slli      t1,0x32
    or t0, t0, t1                 103e6    0062e2b3  or          t0,t0,t1
    sd t0, 8(sp)                  103ea    e416      c.sdsp      t0,8(sp)
```

The same again for the second string, at `0x14950`. The tag is built a second time, because the code generator
handles each IR instruction on its own.

## `v2 = add v0, v1`

```
hello.s                           address  encoding  what the processor gets
────────────────────────────────────────────────────────────────────────────────
    ld t0, 0(sp)                  103ec    6282      c.ldsp      t0,0(sp)
    ld t1, 8(sp)                  103ee    6322      c.ldsp      t1,8(sp)
    and t2, t0, s1                103f0    0092f3b3  and         t2,t0,s1
    beq t2, s1, .Lnot_numbers_v2  103f4    02938663  beq         t2,s1,10420
    and t2, t1, s1                103f8    009373b3  and         t2,t1,s1
    beq t2, s1, .Lnot_numbers_v2  103fc    02938263  beq         t2,s1,10420
    fmv.d.x ft0, t0               10400    f2028053  fmv.d.x     ft0,t0
    fmv.d.x ft1, t1               10404    f20300d3  fmv.d.x     ft1,t1
    fadd.d ft0, ft0, ft1          10408    02107053  fadd.d      ft0,ft0,ft1
    fmv.x.d t0, ft0               1040c    e20002d3  fmv.x.d     t0,ft0
.Ladded_v2:
    sd t0, 16(sp)                 10410    e816      c.sdsp      t0,16(sp)
```

The label names are gone. `.Lnot_numbers_v2` is now simply the address `10420`.

In this program the first `beq` always jumps, because `"hello"` isn't a number. So the six instructions from
`103f8` to `1040c` never run.

## `print v2` and `return`

```
hello.s                           address  encoding  what the processor gets
────────────────────────────────────────────────────────────────────────────────
    ld a0, 16(sp)                 10412    6542      c.ldsp      a0,16(sp)
    call lox_print                10414    364000ef  jal         ra,10778 <lox_print>
```

```
hello.s                           address  encoding  what the processor gets
────────────────────────────────────────────────────────────────────────────────
    ld s1, 32(sp)                 10418    7482      c.ldsp      s1,32(sp)
    ld ra, 24(sp)                 1041a    60e2      c.ldsp      ra,24(sp)
    addi sp, sp, 48               1041c    6145      c.addi16sp  sp,48
    ret                           1041e    8082      c.jr        ra
```

`call` can take two instructions, to reach far away. `lox_print` is close, so the linker shortened it to one
`jal`. This is linker relaxation. `ret` is a jump to the address in `ra`.

## The Slow Path: Joining the Strings

```
hello.s                           address  encoding  what the processor gets
────────────────────────────────────────────────────────────────────────────────
.Lnot_numbers_v2:
    mv a0, t0                     10420    8516      c.mv        a0,t0
    mv a1, t1                     10422    859a      c.mv        a1,t1
    call lox_concat               10424    26c000ef  jal         ra,10690 <lox_concat>
    mv t0, a0                     10428    82aa      c.mv        t0,a0
    j .Ladded_v2                  1042a    b7dd      c.j         10410
```

`lox_concat` returns the new string in `a0`. Then `j` goes back to `10410`, where the result is stored.

---

## The Strings Themselves

The strings are data, so they aren't in the disassembly above.

```
hello.s                           address  bytes
────────────────────────────────────────────────────────────────────────────────
.Lstring_0:
    .quad 5                       14940    05 00 00 00 00 00 00 00
    .ascii "hello"                14948    68 65 6c 6c 6f
    .balign 8                     1494d    00 00 00
.Lstring_1:
    .quad 1                       14950    01 00 00 00 00 00 00 00
    .ascii "!"                    14958    21
```

The length 5 is stored as `05 00 00 ...`, smallest byte first. That is what **little-endian** means. The three
zeros after `hello` are padding, so that the next string starts at a multiple of 8.

---

## What Changed on the Way

| In `hello.s` | In the program | Changed by |
|---|---|---|
| Pseudo-instructions (`li`, `la`, `mv`, `ret`) | Real ones | Assembler |
| 4-byte instructions | 2 bytes where possible | Assembler |
| Label names inside the function | Addresses | Assembler and linker |
| `call` | One `jal` | Linker |
| Comments with the IR | Gone | Assembler |

**A trap in the full output:** the disassembler adds notes such as `# 14940 <OUTLINED_FUNCTION_0+0x10>`. That
isn't what is at the address. Labels that start with `.L` are gone, so it shows the nearest name it still has.
What is really there is `"hello"`.

---

## Make It Yourself

From `lox-rs/`:

```powershell
cargo run -q --bin loxc -- --stack tests/compiled/hello.lox
wsl -e riscv64-unknown-elf-objdump -d -M no-aliases --disassemble=lox_main output/compiled/hello.elf
wsl -e riscv64-unknown-elf-objdump -s -j .rodata output/compiled/hello.elf
```

The last command shows the data. Without `-M no-aliases`, the disassembler shows the friendly names instead.
