// SPDX-License-Identifier: Apache-2.0
// Copyright 2025 KylinSoft Co., Ltd. <https://www.kylinos.cn/>
// See LICENSES for license details.

//! The buddy list owns a writable node in the first page of each free block.
//! Unlinked pages (including entries parked in the PCP) hold no Rust object.

use memaddr::PAGE_SIZE_4K;

unsafe extern "Rust" {
    fn kern_miri_alloc_pages(physical: usize, count: usize);
    fn kern_miri_pool_born(ptr: *mut u8, size: usize, align: usize);
    fn kern_miri_dealloc_pages(physical: usize, count: usize);
}

pub(super) fn link(physical: usize, node: *mut u8) {
    // SAFETY: push_free owns this page exclusively before writing the node.
    unsafe {
        kern_miri_alloc_pages(physical, 1);
        kern_miri_pool_born(node, PAGE_SIZE_4K, PAGE_SIZE_4K);
    }
}

pub(super) fn unlink(physical: usize) {
    // SAFETY: list removal or region retirement ended all accesses to the node.
    unsafe { kern_miri_dealloc_pages(physical, 1) };
}
