// SPDX-License-Identifier: Apache-2.0
// Copyright 2025 KylinSoft Co., Ltd. <https://www.kylinos.cn/>
// See LICENSES for license details.

//! Byte I/O for the x86 boot console on KMiri's port bus.

unsafe extern "Rust" {
    fn kern_miri_port_read(port: u16, size: usize) -> u32;
    fn kern_miri_port_write(port: u16, size: usize, value: u32);
}

/// # Safety
/// The caller must serialize access to a readable UART register.
pub(super) unsafe fn inb(port: u16) -> u8 {
    // SAFETY: the serial driver selected a readable one-byte register.
    unsafe { kern_miri_port_read(port, 1) as u8 }
}

/// # Safety
/// The caller must serialize access to a writable UART register.
pub(super) unsafe fn outb(port: u16, value: u8) {
    // SAFETY: the serial driver selected a writable one-byte register.
    unsafe { kern_miri_port_write(port, 1, value.into()) }
}
