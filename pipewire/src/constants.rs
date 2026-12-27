// Copyright The pipewire-rs Contributors.
// SPDX-License-Identifier: MIT

//! Pipewire constants.

/// Invalid ID that matches any object when used for permissions.
pub const ID_ANY: u32 = pw_sys::PW_ID_ANY;

pub(crate) const fn sdk_str(bytes: &'static [u8]) -> &'static str {
    let Ok(name) = std::ffi::CStr::from_bytes_with_nul(bytes) else {
        panic!("SDK string must have a single trailing NUL")
    };
    let Ok(name) = name.to_str() else {
        panic!("SDK string must be UTF-8")
    };
    name
}

/// SDK factory for native client nodes. The module name is separate.
pub const CLIENT_NODE_FACTORY: &str = sdk_str(pw_sys::PW_CLIENT_NODE_FACTORY);
/// SDK factory for links between ports.
pub const LINK_FACTORY: &str = sdk_str(pw_sys::PW_LINK_FACTORY);
/// SDK factory for nodes backed by a SPA handle.
pub const SPA_NODE_FACTORY: &str = sdk_str(pw_sys::PW_SPA_NODE_FACTORY);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn factories_match_sdk() {
        for (name, raw) in [
            (
                CLIENT_NODE_FACTORY,
                pw_sys::PW_CLIENT_NODE_FACTORY.as_slice(),
            ),
            (LINK_FACTORY, pw_sys::PW_LINK_FACTORY.as_slice()),
            (SPA_NODE_FACTORY, pw_sys::PW_SPA_NODE_FACTORY.as_slice()),
        ] {
            assert_eq!(
                std::ffi::CString::new(name).unwrap().as_bytes_with_nul(),
                raw
            );
        }
    }
}
