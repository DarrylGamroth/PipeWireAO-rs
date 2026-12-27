// Copyright The pipewire-rs Contributors.
// SPDX-License-Identifier: MIT

//! Keep process-wide teardown in its own test executable. The library tests
//! can run live PipeWire loops concurrently and init() is guarded by OnceLock.

#[test]
fn test_init() {
    pipewire::init();
    // SAFETY: this process owns no other PipeWire resources or threads.
    unsafe { pipewire::deinit() };
}
