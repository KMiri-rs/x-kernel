# X-Kernel on KMiri

This single-CPU test entry runs the x86_64 boot UART, CPU-slot setup, and
the native slab and page allocators on `x86_64-unknown-none`. It uses the
KMiri interpreter from the sibling `kmiri` checkout. It does not enter
`kruntime::rust_main`, start a scheduler, deliver interrupts, submit device
DMA, or execute userspace.

## Run

From the X-Kernel root in the KMiri aggregate repository, use the aggregate
nightly with rustc-dev, rust-src, llvm-tools-preview and the bare-metal target.
Allow Cargo to fetch missing dependencies on the first run.

```sh
rustup target add --toolchain nightly-2026-11-16 x86_64-unknown-none
boot/kmiri/run.sh
boot/kmiri/run.sh uaf
```

The script seeds a missing `.config` from the x86_64 QEMU defconfig, runs
`make defconfig` and generates the xconfig constants and Cargo flags. Use
the slab allocator and COM1. The script builds the interpreter and driver
under `target/kmiri-tools`. Set `KMIRI_BIN_DIR` to an absolute directory
containing a matching fork's `miri` and `cargo-miri` to reuse them.
Cargo Miri prepares its own target sysroot. Leave `MIRI_SYSROOT` unset.

A successful run prints `8 kalloc tests passed` and
`X-Kernel KMiri allocator OK` and returns zero. The entry resolves each
selected test exactly once in the typed `.unittest` array and calls the
original descriptor. Missing, duplicate, ignored and failing tests fail the run.
The separate `uaf` invocation **must exit nonzero** with a freed-pointer
diagnostic at `ptr.read_volatile()` in `check_heap`. It deliberately reads
a freed slab object before the cache can reuse its slot.

## Execution model

The BSP starts with IRQs masked. The real serial driver programs the modeled
16550 at port 0x3f8. CPU-slot templates use KMiri's `.cpu_local` segment
and the BSP copy occupies 64 KiB after the 16 MiB interpreter image. GS
selects that copy. The test checks nested IF save/restore without arming
interrupt sources. A 2 MiB range supplies 512 frames, including the frames
reserved by `page_meta::init`. The top 64 KiB is reserved for the interpreter.
The boot page tables map RAM at X-Kernel's `PAGE_OFFSET`. No X-Kernel
image relocation or address-space switch is exercised.

The allocator probes cover aligned and fixed-address allocation, DMA32
inventory, page zeroing, reference retirement, and slab reuse. The test uses
the default Stacked Borrows model with seed 0 and permissive provenance
for integer direct-map addresses. No borrow or data-race check is disabled.
The interpreter build uses `--force-warn=deprecated` for the kernel's
Rust 1.95 atomic API. The low-level x86 crates omit the incompatible
nightly Step implementation. The native kcpu graph retains it.

After generating the platform config, type-check the native path with the
kernel's pinned compiler and platform features.

```sh
cargo +1.95.0 check --locked --target x86_64-unknown-none \
  -p kalloc -p kernel-boot -p kplat -p kcpu \
  --features kalloc/slab,kcpu/fp-simd,kernel-boot/fp-simd
```
