# X-Kernel on KMiri

This single-CPU test entry runs the x86_64 boot UART, CPU-slot setup, and
the native slab and page allocators on `x86_64-unknown-none`. It uses the
KMiri interpreter from the sibling `kmiri` checkout. It does not enter
`kruntime::rust_main`, start a scheduler, deliver interrupts, submit device
DMA, or execute userspace.

`kmiri.toml` explicitly configures one simulated CPU. The kernel's
`NR_CPUS=4` is a compile-time capacity limit; it does not start additional
CPUs in this test entry.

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

After the allocator probes, `unittest::test_run()` runs all tests registered
in the boot binary's `.unittest` array. Only linked crates and enabled
features contribute tests. The runner reports failures, ignored tests and
totals over the boot UART. A successful run has at least one pass and no
failures, prints `X-Kernel KMiri unit tests OK` and returns zero.

The separate `uaf` invocation **must exit nonzero** with a freed-pointer
diagnostic at `ptr.read_volatile()` in `check_heap`. It deliberately reads
a freed slab object before the cache can reuse its slot.

## Execution model

The BSP starts with IRQs masked. The real serial driver programs the modeled
16550 at port 0x3f8. CPU-slot templates use KMiri's `.cpu_local` segment
and the BSP copy occupies 64 KiB after the 16 MiB interpreter image. GS
selects that copy. The test checks nested IF save/restore without arming
interrupt sources. An 8 MiB range supplies 2048 frames, including the frames
reserved by `page_meta::init`. The top 64 KiB is reserved for the interpreter.
The boot page tables map RAM at X-Kernel's `PAGE_OFFSET`. No X-Kernel
image relocation or address-space switch is exercised.

The 513-page zeroing test needs a contiguous 1024-page buddy block before
the allocator releases the excess pages. The test uses the default Stacked
Borrows model with seed 0 and permissive provenance for integer direct-map
addresses. No borrow or data-race check is disabled.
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
