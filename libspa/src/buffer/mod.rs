// Copyright The pipewire-rs Contributors.
// SPDX-License-Identifier: MIT

pub mod meta;

use std::{convert::TryFrom, fmt::Debug, os::fd::RawFd};

#[derive(Copy, Clone, PartialEq, Eq)]
pub struct DataType(spa_sys::spa_data_type);

#[allow(non_upper_case_globals)]
impl DataType {
    pub const Invalid: Self = Self(spa_sys::SPA_DATA_Invalid);
    /// Pointer to memory, the data field in struct [`Data`] is set.
    pub const MemPtr: Self = Self(spa_sys::SPA_DATA_MemPtr);
    /// Generic fd, `mmap` to get to memory
    pub const MemFd: Self = Self(spa_sys::SPA_DATA_MemFd);
    /// Fd to `dmabuf` memory
    pub const DmaBuf: Self = Self(spa_sys::SPA_DATA_DmaBuf);
    /// Memory is identified with an id
    pub const MemId: Self = Self(spa_sys::SPA_DATA_MemId);

    pub fn from_raw(raw: spa_sys::spa_data_type) -> Self {
        Self(raw)
    }

    pub fn as_raw(&self) -> spa_sys::spa_data_type {
        self.0
    }
}

impl std::fmt::Debug for DataType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = format!(
            "DataType::{}",
            match *self {
                Self::Invalid => "Invalid",
                Self::MemPtr => "MemPtr",
                Self::MemFd => "MemFd",
                Self::DmaBuf => "DmaBuf",
                Self::MemId => "MemId",
                _ => "Unknown",
            }
        );
        f.write_str(&name)
    }
}

bitflags::bitflags! {
    #[derive(Debug, PartialEq, Eq, Clone, Copy)]
    pub struct DataFlags: u32 {
        /// Data is readable.
        const READABLE = spa_sys::SPA_DATA_FLAG_READABLE;
        /// Data is writable.
        const WRITABLE = spa_sys::SPA_DATA_FLAG_WRITABLE;
        /// Data pointer can be changed.
        const DYNAMIC = spa_sys::SPA_DATA_FLAG_DYNAMIC;
        const READWRITE = Self::READABLE.bits() | Self::WRITABLE.bits();
        /// Data can be mapped with a direct mmap/munmap pair.
        const MAPPABLE = spa_sys::SPA_DATA_FLAG_MAPPABLE;
        /// Storage is actually backed by huge pages.
        const HUGE_PAGES = spa_sys::SPA_DATA_FLAG_HUGE_PAGES;
        /// The actual huge-page size is 2 MiB.
        const HUGE_2MB = spa_sys::SPA_DATA_FLAG_HUGE_2MB;
        /// The actual huge-page size is 1 GiB.
        const HUGE_1GB = spa_sys::SPA_DATA_FLAG_HUGE_1GB;
    }
}

#[repr(transparent)]
pub struct Data(spa_sys::spa_data);

impl Data {
    pub fn as_raw(&self) -> &spa_sys::spa_data {
        &self.0
    }

    pub fn type_(&self) -> DataType {
        DataType::from_raw(self.0.type_)
    }

    pub fn flags(&self) -> DataFlags {
        DataFlags::from_bits_retain(self.0.flags)
    }

    pub fn fd(&self) -> RawFd {
        // We don't have a reliable way of checking if the fd is invalid or uninitialized, so we just return it as a RawFd.
        // The client side will need to use unsafe if they want to manipulate the file descriptor.
        self.0.fd as RawFd
    }

    pub fn data(&mut self) -> Option<&mut [u8]> {
        // FIXME: For safety, perhaps only return a non-mut slice when DataFlags::WRITABLE is not set?
        if self.0.data.is_null() || self.0.maxsize > isize::MAX as u64 {
            None
        } else {
            unsafe {
                Some(std::slice::from_raw_parts_mut(
                    self.0.data as *mut u8,
                    usize::try_from(self.0.maxsize).ok()?,
                ))
            }
        }
    }

    pub fn chunk(&self) -> &Chunk {
        assert_ne!(self.0.chunk, std::ptr::null_mut());
        unsafe {
            let chunk: *const spa_sys::spa_chunk = self.0.chunk;
            &*(chunk as *const Chunk)
        }
    }

    pub fn chunk_mut(&mut self) -> &mut Chunk {
        assert_ne!(self.0.chunk, std::ptr::null_mut());
        unsafe {
            let chunk: *mut spa_sys::spa_chunk = self.0.chunk;
            &mut *(chunk as *mut Chunk)
        }
    }
}

impl Debug for Data {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Data")
            .field("type", &self.type_())
            .field("flags", &self.flags())
            .field("fd", &self.fd())
            .field("data", &self.0.data) // Only print the pointer here, as we don't want to print a (potentially very big) slice.
            .field("chunk", &self.chunk())
            .finish()
    }
}

bitflags::bitflags! {
    #[derive(Debug, PartialEq, Eq, Clone, Copy)]
    pub struct ChunkFlags: i32 {
        /// Chunk data is corrupted in some way
        const CORRUPTED = 1<<0;
        /// Chunk data is empty and represents media-neutral data.
        const EMPTY = 1<<1;
    }
}

#[repr(transparent)]
pub struct Chunk(spa_sys::spa_chunk);

impl Chunk {
    pub fn as_raw(&self) -> &spa_sys::spa_chunk {
        &self.0
    }

    pub fn size(&self) -> u64 {
        self.0.size
    }

    pub fn size_mut(&mut self) -> &mut u64 {
        &mut self.0.size
    }

    pub fn offset(&self) -> u64 {
        self.0.offset
    }

    pub fn offset_mut(&mut self) -> &mut u64 {
        &mut self.0.offset
    }

    pub fn stride(&self) -> i64 {
        self.0.stride
    }

    pub fn stride_mut(&mut self) -> &mut i64 {
        &mut self.0.stride
    }

    pub fn flags(&self) -> ChunkFlags {
        ChunkFlags::from_bits_retain(self.0.flags)
    }

    /// Sets the chunk flags.
    pub fn set_flags(&mut self, flags: ChunkFlags) {
        self.0.flags = flags.bits();
    }
}

impl Debug for Chunk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Chunk")
            .field("offset", &self.offset())
            .field("size", &self.size())
            .field("stride", &self.stride())
            .field("flags", &self.flags())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(raw: &mut spa_sys::spa_chunk) -> &mut Chunk {
        // SAFETY: `Chunk` is a transparent wrapper around `spa_chunk`.
        unsafe { &mut *(raw as *mut _ as *mut Chunk) }
    }

    #[test]
    fn chunk_flags_can_be_replaced() {
        let mut raw = spa_sys::spa_chunk {
            offset: 0,
            size: 0,
            stride: 0,
            flags: ChunkFlags::CORRUPTED.bits(),
            reserved: 0,
        };

        chunk(&mut raw).set_flags(ChunkFlags::EMPTY);

        assert_eq!(chunk(&mut raw).flags(), ChunkFlags::EMPTY);
    }

    #[test]
    fn data_flags_report_actual_huge_page_backing() {
        assert_eq!(DataFlags::HUGE_PAGES.bits(), 1 << 28);
        assert_eq!(DataFlags::HUGE_2MB.bits(), 1 << 29);
        assert_eq!(DataFlags::HUGE_1GB.bits(), 1 << 30);
    }
}
