// SPDX-License-Identifier: Apache-2.0
// Copyright 2025 KylinSoft Co., Ltd. <https://www.kylinos.cn/>
// See LICENSES for license details.

/// # Safety
///
/// The CPU must have permission for port I/O. `port` must identify the
/// intended UART register, and reading it must be valid in the current
/// device state. Serialize access with other users of the UART.
#[inline]
pub(super) unsafe fn inb(port: u16) -> u8 {
    let value: u8;
    // SAFETY: performs one x86 port-I/O read from the caller-specified UART register.
    unsafe {
        core::arch::asm!(
            "in al, dx",
            in("dx") port,
            out("al") value,
            options(nomem, nostack, preserves_flags)
        );
    }
    value
}

/// # Safety
///
/// The CPU must have permission for port I/O. `port` must identify the
/// intended UART register, and writing it must be valid in the current
/// device state. Serialize access with other users of the UART.
#[inline]
pub(super) unsafe fn outb(port: u16, value: u8) {
    // SAFETY: performs one x86 port-I/O write to the caller-specified UART register.
    unsafe {
        core::arch::asm!(
            "out dx, al",
            in("dx") port,
            in("al") value,
            options(nomem, nostack, preserves_flags)
        );
    }
}
