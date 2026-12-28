# RISC-V References

## Links
- Up: [[07-codegen/README]]
- Related: [[07-codegen/expressions-to-riscv]] [[07-codegen/calling-conventions]] [[07-codegen/instruction-selection]] [[lox-rs/COMPILER]]
- Down: —

| Reference | Best for |
|---|---|
| [RISC-V reference card (PDF)](https://www.cs.sfu.ca/~ashriram/Courses/CS295/assets/notebooks/RISCV/RISCV_CARD.pdf) | **Start here.** A few pages with the opcodes, formats, what each instruction does, and pseudoinstructions |
| [riscv-isadoc](https://msyksphinz-self.github.io/riscv-isadoc/) | Looking up one instruction, including the double-precision ones such as `fadd.d` and `fmv.d.x` |
| [Project F cheat sheet](https://projectf.io/posts/riscv-cheat-sheet/) | A friendly introduction with examples. No floating point |
| [rvcodec.js](https://luplab.gitlab.io/rvcodecjs/) | Seeing how an instruction's bits are laid out, or decoding bits back into an instruction |
| [Official ISA manual](https://docs.riscv.org/reference/isa/) | The final word when two sources disagree |
| [Calling convention](https://github.com/riscv-non-isa/riscv-elf-psabi-doc/blob/master/riscv-cc.adoc) | Which registers hold arguments, and which ones a function must preserve |
| [Compiler Explorer](https://godbolt.org/) | Seeing what a real compiler generates from C. Choose a RISC-V compiler |

Links checked on 2026-12-28.

## Pseudoinstructions

Some names in the generated `.s` files aren't real instructions. `li`, `mv`, `call`, `ret` and `fneg.d` are
**pseudoinstructions**, which the assembler replaces with real ones. For example,
`li s1, 0x7ffc000000000000` becomes `lui`, `addiw` and `slli`.

To see the real instructions, run this from `lox-rs/` after compiling `milestone.lox`:

```powershell
wsl -e riscv64-unknown-elf-objdump -d -M no-aliases --disassemble=lox_main output/compiled/milestone.elf
```

Names that start with `c.` are 2-byte compressed versions, which the assembler picks to save space.
