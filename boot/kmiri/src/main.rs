// SPDX-License-Identifier: Apache-2.0
// Copyright 2025 KylinSoft Co., Ltd. <https://www.kylinos.cn/>
// See LICENSES for license details.

//! A single-BSP entry for the x86 boot console, CPU slots and allocator.

#![no_std]
#![no_main]

use core::{alloc::Layout, panic::PanicInfo, ptr::NonNull};

use kaddr_layout::{p2v, v2p};
use kalloc::{UsageKind, global_allocator};
use kernel_boot::bootln;
use memaddr::{PAGE_SIZE_4K as PAGE, PhysAddr, PhysAddrRange};

unsafe extern "Rust" {
    safe fn kern_miri_current_cpu() -> usize;
    safe fn kern_miri_memory_map_len() -> usize;
    fn kern_miri_memory_map_entry(
        index: usize,
        base: *mut usize,
        len: *mut usize,
        kind: *mut u32,
    ) -> bool;
    fn kern_miri_alloc_pages(physical: usize, count: usize);
    fn kern_miri_pool_born(address: *mut u8, bytes: usize, align: usize);
}

#[panic_handler]
fn panic(info: &PanicInfo<'_>) -> ! {
    bootln!("KMiri panic: {info}");
    unsafe extern "C" {
        safe fn abort() -> !;
    }
    abort()
}

// SAFETY: this binary owns the unique KMiri entry with the Rust startup ABI.
#[unsafe(no_mangle)]
fn miri_start(_: isize, _: *const *const u8) -> isize {
    let cpu = kcpu_slot::CpuId::new(kern_miri_current_cpu());
    bootln!("X-Kernel KMiri BSP {}", cpu.as_usize());
    assert_eq!(cpu.as_usize(), 0);
    assert!(!karch::local_irq_enabled());
    kplat::cpu::boot_cpu_init(cpu);
    assert_eq!(kplat::cpu::id(), cpu);
    assert!(kplat::cpu::is_bsp());
    assert_eq!(kcpu_slot::current_area().unwrap().cpu(), cpu);
    // No IRQ source is armed. Exercise both saved IF states, including the
    // masking used for the GS-relative scalar access in cpu::id.
    karch::enable_local_irq();
    assert_eq!(kplat::cpu::id(), cpu);
    assert!(karch::local_irq_enabled());
    let outer = karch::save_irq_and_disable();
    let inner = karch::save_irq_and_disable();
    karch::restore_irq(inner);
    assert!(!karch::local_irq_enabled());
    karch::restore_irq(outer);
    assert!(karch::local_irq_enabled());
    karch::disable_local_irq();
    bootln!("CPU slots and IRQ masks ready");
    init_memory();
    check_pages();
    check_heap();
    run_allocator_tests();
    bootln!("X-Kernel KMiri allocator OK");
    0
}

fn init_memory() {
    unsafe extern "C" {
        fn __kernel_end();
    }
    let (mut base, mut len, mut kind) = (0, 0, 0);
    assert_eq!(kern_miri_memory_map_len(), 1);
    // SAFETY: entry zero exists and all three output slots are writable.
    assert!(unsafe { kern_miri_memory_map_entry(0, &mut base, &mut len, &mut kind) });
    assert_eq!((base, kind), (0, 1));
    assert_eq!(
        kcpu_slot::cpu_area_base(0),
        __kernel_end as *const () as usize
    );
    let first = v2p(kcpu_slot::cpu_area_base(0)) + kcpu_slot::area_size();
    assert!(first < len && len.is_multiple_of(PAGE));
    let mut free =
        [PhysAddrRange::try_from_start_size(PhysAddr::from(first), len - first).unwrap()];

    let map_metadata = |range: PhysAddrRange| {
        let address = p2v(range.start.as_usize()) as *mut u8;
        assert!(range.size().is_multiple_of(PAGE));
        // SAFETY: page_meta selected this exclusive, permanent reservation
        // from the BSP's direct-mapped RAM before initializing any descriptor.
        unsafe {
            kern_miri_alloc_pages(range.start.as_usize(), range.size() / PAGE);
            kern_miri_pool_born(address, range.size(), PAGE);
        }
        NonNull::new(address).ok_or(page_meta::PageMetaError::InvalidRange)
    };
    // SAFETY: the only CPU owns all RAM after the image and its slot copy.
    // The callback permanently reserves the metadata backing before its first write.
    let table = unsafe { page_meta::init(&mut free, map_metadata) }.unwrap();
    // SAFETY: the BSP publishes once, keeping the reserved pages permanently mapped.
    let table = unsafe { page_meta::publish(table) }.unwrap();
    kalloc::global_init(p2v(free[0].start.as_usize()), free[0].size());
    let covered = table.covered_pages();
    let reserved = (covered * size_of::<page_meta::PageMeta>()).div_ceil(PAGE);
    assert_eq!(global_allocator().total_pages(), covered - reserved);
    bootln!(
        "{} allocator ready, {} pages",
        global_allocator().name(),
        global_allocator().total_pages()
    );
}

fn check_pages() {
    let allocator = global_allocator();
    let before = allocator.available_pages();
    let kind = UsageKind::PageTable;
    let base = allocator.alloc_pages(8, 8 * PAGE, kind).unwrap();
    assert_eq!(base % (8 * PAGE), 0);
    allocator.dealloc_pages(base, 8, kind);
    assert_eq!(allocator.alloc_pages_at(base, 8, 8 * PAGE, kind), Ok(base));
    allocator.dealloc_pages(base, 8, kind);
    assert_eq!(allocator.available_pages(), before);
    let dma = allocator.alloc_dma_pages(2, PAGE, UsageKind::Dma).unwrap();
    assert!(v2p(dma) + 2 * PAGE <= 1 << 32);
    allocator.dealloc_dma_pages(dma, 2, UsageKind::Dma);
    assert_eq!(allocator.usages().get(UsageKind::Dma), 0);

    let page = kalloc::alloc_zeroed_page_ref(kind).unwrap();
    let pfn = page.pfn();
    let alias = page.try_clone_ref().unwrap();
    drop(page);
    let address = p2v(alias.phys_addr().as_usize()) as *const u8;
    // SAFETY: alias retains this zeroed page while we inspect both ends.
    assert_eq!(
        unsafe { (address.read(), address.add(PAGE - 1).read()) },
        (0, 0)
    );
    drop(alias);
    assert_eq!(kalloc::alloc_page_ref(kind).unwrap().pfn(), pfn);
    assert_eq!(allocator.usages().get(kind), 0);
    bootln!("buddy and page cache OK");
}

fn check_heap() {
    let allocator = global_allocator();
    let layout = Layout::from_size_align(33, 16).unwrap();
    let ptr = allocator.alloc(layout).unwrap();
    assert_eq!(ptr.addr().get() % layout.align(), 0);
    // SAFETY: the returned live allocation owns all layout.size() bytes.
    unsafe { ptr.write_bytes(0xa5, layout.size()) };
    allocator.dealloc(ptr, layout);
    #[cfg(all(miri, feature = "check-uaf"))]
    // SAFETY: intentionally violate the live-object requirement in this
    // interpreter-only negative case. This must fail before the slot is reused.
    unsafe {
        ptr.read_volatile()
    };
    let reused = allocator.alloc(layout).unwrap();
    assert_eq!(reused.addr(), ptr.addr());
    allocator.dealloc(reused, layout);
    assert_eq!(allocator.usages().get(UsageKind::RustHeap), 0);
    bootln!("slab reuse OK");
}

fn run_allocator_tests() {
    use unittest::{TestDescriptor, TestResult, Testable};
    unsafe extern "C" {
        static __unittest_start: u8;
        static __unittest_end: u8;
    }

    const SELECTED: &[&str] = &[
        "global_buddy_tracks_only_free_heads_in_resident_metadata",
        "physical_inventory_does_not_reserve_a_second_bitmap",
        "test_refill_fills_cache",
        "test_refill_returns_rounding_slack",
        "exact_range_clones_only_selected_pages_and_releases_the_rest",
        "compound_split_preserves_failed_owner_and_cleans_unconsumed_children",
        "test_cached_objects_keep_slab_backing_live_until_drained",
        "test_non_slab_layouts_use_matching_page_allocation_and_release",
    ];
    let start = &raw const __unittest_start;
    let bytes = (&raw const __unittest_end).addr() - start.addr();
    let size = size_of::<TestDescriptor>();
    assert!(bytes.is_multiple_of(size) && bytes > 0);
    assert!(start.cast::<TestDescriptor>().is_aligned());
    // SAFETY: KMiri collects the homogeneous .unittest statics in one immutable,
    // aligned array whose bounds are supplied by the machine description.
    let tests =
        unsafe { core::slice::from_raw_parts(start.cast::<TestDescriptor>(), bytes / size) };
    for &name in SELECTED {
        let mut matches = tests
            .iter()
            .filter(|t| t.module.starts_with("kalloc::") && t.name == name);
        let test = matches
            .next()
            .unwrap_or_else(|| panic!("missing kalloc test {name}"));
        assert!(matches.next().is_none());
        assert_eq!(test.magic, TestDescriptor::MAGIC);
        assert_eq!(test.run(), TestResult::Ok);
        bootln!("ok {}::{}", test.module, name);
    }
    bootln!("{} kalloc tests passed", SELECTED.len());
}
