// SPDX-License-Identifier: Apache-2.0
// Copyright 2025 KylinSoft Co., Ltd. <https://www.kylinos.cn/>
// See LICENSES for license details.

//! Notify at the public allocation boundary, above both per-CPU caches.
//! Cached slab objects stay part of their pool until a caller acquires them.

use core::{alloc::Layout, ptr::NonNull};

use kaddr_layout::v2p;
use memaddr::PAGE_SIZE_4K;

unsafe extern "Rust" {
    fn kern_miri_alloc_pages(physical: usize, count: usize);
    fn kern_miri_pool_born(ptr: *mut u8, size: usize, align: usize);
    fn kern_miri_dealloc_pages(physical: usize, count: usize);
    fn kern_miri_object_born(ptr: *mut u8, size: usize, align: usize) -> *mut u8;
    fn kern_miri_object_died_layout(ptr: *mut u8, size: usize, align: usize) -> *mut u8;
}

pub(super) fn pages_born(address: usize, count: usize) {
    // SAFETY: the allocator has removed these contiguous pages from inventory.
    // They become writable Rust memory before the caller can initialize them.
    unsafe {
        kern_miri_alloc_pages(v2p(address), count);
        kern_miri_pool_born(
            address as *mut u8,
            super::pages_to_bytes(count),
            PAGE_SIZE_4K,
        );
    }
}

pub(super) fn pages_died(address: usize, count: usize) {
    // SAFETY: the owner has retired the range before returning it to inventory.
    unsafe { kern_miri_dealloc_pages(v2p(address), count) };
}

pub(super) fn object_born(ptr: NonNull<u8>, layout: Layout) -> NonNull<u8> {
    if layout.size() == 0 {
        return ptr;
    }
    // SAFETY: the allocator supplied a fresh non-null object of this layout.
    // The shim preserves its address and attaches the new object's provenance.
    unsafe {
        NonNull::new_unchecked(kern_miri_object_born(
            ptr.as_ptr(),
            layout.size(),
            layout.align(),
        ))
    }
}

pub(super) fn object_died(ptr: NonNull<u8>, layout: Layout) -> NonNull<u8> {
    if layout.size() == 0 {
        return ptr;
    }
    // SAFETY: deallocation transfers ownership back to the allocator. KMiri
    // checks the layout and returns the same non-null address in the pool.
    unsafe {
        NonNull::new_unchecked(kern_miri_object_died_layout(
            ptr.as_ptr(),
            layout.size(),
            layout.align(),
        ))
    }
}
