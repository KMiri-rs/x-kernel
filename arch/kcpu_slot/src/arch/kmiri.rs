// SPDX-License-Identifier: Apache-2.0
// Copyright 2025 KylinSoft Co., Ltd. <https://www.kylinos.cn/>
// See LICENSES for license details.

//! KMiri x86_64 slot templates and GS-relative access.

const MSR: u32 = 0;
const IA32_GS_BASE: u32 = 0xc000_0101;

unsafe extern "Rust" {
    fn kern_miri_alloc_pages(physical: usize, count: usize);
    fn kern_miri_link_section_copy(name: *const u8, len: usize, destination: *mut u8);
    safe fn kern_miri_cpu_reg_read(kind: u32, index: u32) -> u64;
    fn kern_miri_cpu_reg_write(kind: u32, index: u32, value: u64);
}

/// # Safety
/// The caller owns the contiguous reserved CPU area in the direct map.
/// It must be unused and at least as large as the whole template.
pub(crate) unsafe fn copy_template(base: *mut u8, size: usize) {
    const SECTION: &[u8] = b".cpu_local";
    const PAGE: usize = 4096;
    assert!(size.is_multiple_of(PAGE) && base.addr().is_multiple_of(PAGE));
    // SAFETY: the boot reservation covers the complete copy. KMiri copies
    // each template separately, preserving its allocation and provenance.
    unsafe {
        kern_miri_alloc_pages(kaddr_layout::v2p(base.addr()), size / PAGE);
        kern_miri_link_section_copy(SECTION.as_ptr(), SECTION.len(), base);
    }
}

pub(crate) fn current_base() -> usize {
    let base = kern_miri_cpu_reg_read(MSR, IA32_GS_BASE) as usize;
    let offset = crate::__cpu_slot_symbol_offset!(crate::layout::CPU_SLOT_SELF_PTR);
    // SAFETY: set_current_base initializes the GS self-pointer before publication.
    unsafe { ((base + offset) as *const usize).read() }
}

/// # Safety
/// The caller exclusively owns the initialized, permanent area on this CPU.
pub(crate) unsafe fn set_current_base(value: usize) {
    let offset = crate::__cpu_slot_symbol_offset!(crate::layout::CPU_SLOT_SELF_PTR);
    // SAFETY: the copied self-pointer slot belongs to the caller's area.
    unsafe { ((value + offset) as *mut usize).write(value) };
    // SAFETY: GS now refers to a complete area with an initialized self-pointer.
    unsafe { kern_miri_cpu_reg_write(MSR, IA32_GS_BASE, value as u64) };
}

crate::single_instr::impl_single_instr_fallback_arith!(
    u8, u16, u32, u64, usize, i8, i16, i32, i64, isize
);
crate::single_instr::impl_single_instr_fallback_load_store!(
    u8, u16, u32, u64, usize, i8, i16, i32, i64, isize, bool
);
