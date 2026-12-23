// SPDX-License-Identifier: Apache-2.0
// Copyright 2025 KylinSoft Co., Ltd. <https://www.kylinos.cn/>
// See LICENSES for license details.

//! Map x86 IF to the interrupt mask on the active KMiri CPU.

unsafe extern "Rust" {
    safe fn kern_miri_irq_enable();
    safe fn kern_miri_irq_disable();
    safe fn kern_miri_irq_is_enabled() -> bool;
}

/// Enable maskable interrupts on this CPU.
pub fn enable_local_irq() {
    kern_miri_irq_enable();
}

/// Disable maskable interrupts on this CPU.
pub fn disable_local_irq() {
    kern_miri_irq_disable();
}

/// Read the current interrupt flag.
pub fn local_irq_enabled() -> bool {
    kern_miri_irq_is_enabled()
}

/// Save the IF bit of RFLAGS and mask interrupts.
pub fn save_irq_and_disable() -> usize {
    let flags = usize::from(local_irq_enabled()) << 9;
    disable_local_irq();
    flags
}

/// Restore the mask saved by [`save_irq_and_disable`].
pub fn restore_irq(flags: usize) {
    if flags != 0 {
        enable_local_irq();
    } else {
        disable_local_irq();
    }
}

/// Compatibility alias for [`enable_local_irq`].
#[inline]
pub fn enable_irq() {
    enable_local_irq()
}

/// Compatibility alias for [`disable_local_irq`].
#[inline]
pub fn disable_irq() {
    disable_local_irq()
}

/// Compatibility alias for [`local_irq_enabled`].
#[inline]
pub fn irq_enabled() -> bool {
    local_irq_enabled()
}
