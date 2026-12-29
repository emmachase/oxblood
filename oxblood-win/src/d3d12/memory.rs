//! Buffers the CPU can see.

use std::ptr::{null, null_mut};

use super::api as dx;
use super::device::Device;
use crate::com::{Com, Failed, check};

/// In a buffer a row of texels begins at a multiple of this.
pub(super) const PITCH: usize = 256;

/// Memory the CPU writes and the card reads over the bus. It's mapped for as long as it exists.
pub(super) struct Upload {
    pub(super) object: Com<dx::Resource>,
    at: *mut u8,
    pub(super) size: usize,
}

impl Upload {
    pub(super) fn new(device: &Device, size: usize) -> Result<Self, Failed> {
        let object = device.make_buffer(size, dx::HEAP_UPLOAD, dx::State::GENERIC_READ)?;
        let mut at = null_mut();
        // SAFETY: a buffer has one part, and null says that all of it may be read
        check(unsafe { object.map(0, null(), &mut at) }, "Map")?;
        Ok(Self { object, at, size })
    }

    /// Copies `what` to `at`, a multiple of what its records are aligned to. The card must not be reading there.
    pub(super) fn write<T: Copy>(&self, at: usize, what: &[T]) {
        let bytes = size_of_val(what);
        assert!(at <= self.size && bytes <= self.size - at && at.is_multiple_of(align_of::<T>()));
        // SAFETY: there's room for it, the buffer is mapped, and nobody has a reference to its memory
        unsafe { self.at.add(at).cast::<T>().copy_from_nonoverlapping(what.as_ptr(), what.len()) };
    }

    /// Where the card finds it.
    pub(super) fn address(&self) -> u64 {
        self.object.get_gpu_virtual_address()
    }
}

/// Memory the card writes and the CPU reads.
pub(super) struct Download {
    pub(super) object: Com<dx::Resource>,
    size: usize,
}

impl Download {
    pub(super) fn new(device: &Device, size: usize) -> Result<Self, Failed> {
        let object = device.make_buffer(size, dx::HEAP_READBACK, dx::State::COPY_DEST)?;
        Ok(Self { object, size })
    }

    /// Shows what's in it. The card has to be done with it.
    pub(super) fn read<R>(&self, look: impl FnOnce(&[u8]) -> R) -> Result<R, Failed> {
        let mut at = null_mut();
        // SAFETY: a buffer has one part, and null says that all of it may be read
        check(unsafe { self.object.map(0, null(), &mut at) }, "Map")?;
        // SAFETY: the memory is as big as this and stays mapped until `look` is done. The card has written it.
        let out = look(unsafe { std::slice::from_raw_parts(at, self.size) });
        // SAFETY: it was mapped, and nobody looks at it anymore
        unsafe { self.object.unmap(0, null()) };
        Ok(out)
    }

    /// Rows of `row` bytes that begin [`PITCH`] apart, without what's between them.
    pub(super) fn rows(&self, row: usize) -> Result<Vec<u8>, Failed> {
        let pitch = row.next_multiple_of(PITCH);
        self.read(|bytes| bytes.chunks_exact(pitch).flat_map(|line| &line[..row]).copied().collect())
    }
}
