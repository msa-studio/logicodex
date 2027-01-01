> **Historical documentation (2026-12-28):** This file is retained as an archive of the earlier design/guide set. It is not the current language authority. For current behavior, read [`README.md`](../../../README.md), [`docs/HANDBOOK.md`](../../HANDBOOK.md), and [`docs/CAPABILITY_MATRIX.md`](../../CAPABILITY_MATRIX.md).

# Appendix C: Rujukan & Bibliografi

---

## Rujukan Utama

1. **Logicodex Language White Paper (v1.21 Baseline)** — [`WHITE_PAPER_v121.md`](../../archive/WHITE_PAPER_v121.md) dalam arkib repositori
   - Mohamad Supardi Abdul (2026). *Dual-Syntax, Context-Aware, LLVM-Backed Compiler Research*. Dokumen spesifikasi baseline formal yang menjadi asas kepada semua pembangunan v1.21–v1.45.

2. **The LLVM Compiler Infrastructure Project** — https://llvm.org/
   - Lattner, C., & Adve, V. (2004). LLVM: A Compilation Framework for Lifelong Program Analysis & Transformation. *CGO 2004*.

3. **WebAssembly** — https://webassembly.org/
   - Haas, A., et al. (2017). Bringing the Web up to Speed with WebAssembly. *PLDI 2017*.

4. **Rust FFI — The Rustonomicon** — https://doc.rust-lang.org/nomicon/ffi.html
   - The Rust Programming Language. *Foreign Function Interface*.

5. **Freestanding and Hosted Implementations — cppreference** — https://en.cppreference.com/w/cpp/freestanding
   - C++ Standard: Freestanding and hosted implementations.

6. **Intel Intrinsics Guide** — https://www.intel.com/content/www/us/en/docs/intrinsics-guide/index.html
   - Intel Corporation. *Intel 64 and IA-32 Architectures Software Developer's Manual*.

7. **Clang** — https://clang.llvm.org/
   - Clang: a C language family frontend for LLVM.

## Kertas Akademik Berkaitan

8. **Capability-Based Security**
   - Dennis, J. B., & Van Horn, E. C. (1966). Programming Semantics for Multiprogrammed Computations. *Communications of the ACM*, 9(3), 143-155.
   - Miller, M. S., Yee, K., & Shapiro, J. (2003). Capability Myths Demolished. *SOSP 2003*.

9. **Actor Model**
   - Hewitt, C., Bishop, P., & Steiger, R. (1973). A Universal Modular Actor Formalism for Artificial Intelligence. *IJCAI 1973*.
   - Agha, G. (1986). *Actors: A Model of Concurrent Computation in Distributed Systems*. MIT Press.

10. **Zero-Copy Communication**
   - Druschel, P., & Peterson, L. L. (1993). Fbufs: A High-Bandwidth Cross-Domain Transfer Facility. *SOSP 1993*.

11. **Lock-Free Data Structures**
    - Herlihy, M., & Shavit, N. (2008). *The Art of Multiprocessor Programming*. Morgan Kaufmann.
    - Michael, M. M., & Scott, M. L. (1996). Simple, Fast, and Practical Non-Blocking and Blocking Concurrent Queue Algorithms. *PODC 1996*.

12. **Event-Driven I/O (epoll)**
    - Banga, G., Mogul, J. C., & Druschel, P. (1999). A Scalable and Explicit Event Delivery Mechanism for UNIX. *USENIX ATC 1999*.

13. **WebAssembly System Interface (WASI)**
    - Clark, D. (2019). *Standardizing WASI: A system interface to run WebAssembly outside the web*. Mozilla Hacks.

14. **Pointer Provenance**
    - Memarian, K., et al. (2019). Exploring C Semantics and Pointer Provenance. *POPL 2019*.
    - Lee, J., et al. (2018). Reconciling High-Level Optimizations and Low-Level Code in LLVM. *OOPSLA 2018*.

15. **RAII (Resource Acquisition Is Initialization)**
    - Stroustrup, B. (1994). *The Design and Evolution of C++*. Addison-Wesley.

## Dokumentasi Projek

16. **Raylib** — https://www.raylib.com/
    - Santiago, R. (2015-2024). *Raylib: A simple and easy-to-use library to enjoy videogames programming*.

17. **Rust Programming Language** — https://www.rust-lang.org/
    - The Rust Team. *The Rust Programming Language* (various editions).

18. **Zig Programming Language** — https://ziglang.org/
    - Kelley, A. (2016-2024). *Zig: A general-purpose programming language and build system*.

19. **Go Programming Language** — https://go.dev/
    - Griesemer, R., Pike, R., & Thompson, K. (2009). *The Go Programming Language*.

## Spesifikasi dan Standard

20. **IEEE 754-2008** — Standard for Floating-Point Arithmetic
21. **ISO/IEC 14882:2020** — C++20 Standard
22. **ECMA-404** — The JSON Data Interchange Syntax
23. **WebAssembly Core Specification v2.0** — https://webassembly.github.io/spec/core/

---

*Dokumen white paper ini merujuk kepada sumber-sumber di atas untuk konsep dan teknologi yang mendasari rekabentuk Logicodex. Setiap tuntutan teknikal dalam white paper ini boleh disemak terhadap kod sumber terbuka di repositori Logicodex.*
