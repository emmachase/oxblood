//! The card's memory. Vulkan only promises 4096 allocations, so textures share big blocks.

use std::ptr::null_mut;

use super::api as vk;
use super::{Error, Gpu, check};

/// Free bytes of a block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Span {
    pub(super) at: u64,
    pub(super) size: u64,
}

pub(super) struct Block {
    pub(super) memory: vk::DeviceMemory,
    size: u64,
    memory_kind: u32,
    /// By place, and never two that touch
    free: Vec<Span>,
}

/// Where something is. `size` 0 is nowhere.
#[derive(Clone, Copy, Default)]
pub(super) struct Place {
    pub(super) memory: vk::DeviceMemory,
    pub(super) at: u64,
    size: u64,
    /// It has an allocation of its own
    alone: bool,
}

const BLOCK_SIZE: u64 = 32 << 20;
/// What's bigger gets an allocation of its own
const MOST_SHARED: u64 = 8 << 20;

/// Takes `size` bytes at a multiple of `align` from the first span that has them.
pub(super) fn take_span(free: &mut Vec<Span>, size: u64, align: u64) -> Option<u64> {
    let i = free.iter().position(|f| f.at.next_multiple_of(align) + size <= f.at + f.size)?;
    let f = free[i];
    let at = f.at.next_multiple_of(align);
    let end = f.at + f.size;
    // What's left before and after it
    let before = Span { at: f.at, size: at - f.at };
    let after = Span { at: at + size, size: end - at - size };
    free.splice(i..=i, [before, after].into_iter().filter(|s| s.size > 0));
    Some(at)
}

pub(super) fn give_span(free: &mut Vec<Span>, given: Span) {
    let i = free.iter().take_while(|f| f.at < given.at).count();
    let mut s = given;
    if i < free.len() && s.at + s.size == free[i].at {
        s.size += free[i].size;
        free.remove(i);
    }
    if i > 0 && free[i - 1].at + free[i - 1].size == s.at {
        free[i - 1].size += s.size;
        return;
    }
    free.insert(i, s);
}

/// A buffer with memory of its own that the CPU sees at `mapped`.
#[derive(Clone, Copy)]
pub(super) struct Buffer {
    pub(super) object: vk::Buffer,
    memory: vk::DeviceMemory,
    pub(super) mapped: *mut u8,
    pub(super) size: usize,
}

impl Default for Buffer {
    fn default() -> Self {
        Self { object: vk::Buffer::NULL, memory: vk::DeviceMemory::NULL, mapped: null_mut(), size: 0 }
    }
}

impl Gpu {
    fn allocate(&self, size: u64, memory_kind: u32) -> Result<vk::DeviceMemory, Error> {
        let d = self.device();
        let info = vk::MemoryAllocateInfo { size, memory_kind, ..vk::MemoryAllocateInfo::DEFAULT };
        // SAFETY: the info points at nothing, and there is a kind with this number
        unsafe { d.create(d.fns.allocate_memory, &info, "vkAllocateMemory") }
    }

    /// Room for an image.
    pub(super) fn place(&mut self, wanted: vk::MemoryRequirements) -> Result<Place, Error> {
        let Some(memory_kind) = self.device().memory_kind(wanted.kinds, 0, vk::MEMORY_DEVICE_LOCAL) else {
            return Err(Error { code: vk::OUT_OF_MEMORY, what: "finding memory for an image".into() });
        };
        let size = wanted.size;
        if size > MOST_SHARED {
            return Ok(Place { memory: self.allocate(size, memory_kind)?, at: 0, size, alone: true });
        }
        for b in self.blocks.iter_mut().filter(|b| b.memory_kind == memory_kind) {
            if let Some(at) = take_span(&mut b.free, size, wanted.align) {
                return Ok(Place { memory: b.memory, at, size, alone: false });
            }
        }
        let memory = self.allocate(BLOCK_SIZE, memory_kind)?;
        let rest = Span { at: size, size: BLOCK_SIZE - size };
        self.blocks.push(Block { memory, size: BLOCK_SIZE, memory_kind, free: vec![rest] });
        Ok(Place { memory, at: 0, size, alone: false })
    }

    pub(super) fn give_back(&mut self, p: Place) {
        if p.size == 0 {
            return;
        }
        if p.alone {
            self.free_memory(p.memory);
            return;
        }
        let many = self.blocks.len() > 1;
        let Some(i) = self.blocks.iter().position(|b| b.memory == p.memory) else { return };
        let b = &mut self.blocks[i];
        give_span(&mut b.free, Span { at: p.at, size: p.size });
        // The last one stays for what comes next
        if many && matches!(b.free[..], [all] if all.size == b.size) {
            self.free_memory(p.memory);
            self.blocks.swap_remove(i);
        }
    }

    pub(super) fn free_memory(&self, memory: vk::DeviceMemory) {
        let d = self.device();
        // SAFETY: callers do this when the card is done with all that was in it
        unsafe { d.destroy(d.fns.free_memory, memory) };
    }

    /// `usage` is some of the `BUFFER_` constants.
    pub(super) fn make_buffer(&self, size: usize, usage: u32, for_reading: bool) -> Result<Buffer, Error> {
        let d = self.device();
        let info = vk::BufferCreateInfo { size: size as u64, usage, ..vk::BufferCreateInfo::DEFAULT };
        // SAFETY: the info points at nothing
        let object = unsafe { d.create(d.fns.create_buffer, &info, "vkCreateBuffer") }?;
        let mut b = Buffer { object, size, ..Buffer::default() };
        match self.back_buffer(&mut b, for_reading) {
            Ok(()) => Ok(b),
            Err(e) => {
                self.drop_buffer(b);
                Err(e)
            }
        }
    }

    fn back_buffer(&self, b: &mut Buffer, for_reading: bool) -> Result<(), Error> {
        let d = self.device();
        let mut wanted = vk::MemoryRequirements::DEFAULT;
        // SAFETY: the buffer was just made
        unsafe { (d.fns.get_buffer_memory_requirements)(d.handle, b.object, &mut wanted) };
        let good = if for_reading { vk::MEMORY_HOST_CACHED } else { 0 };
        let Some(memory_kind) = d.memory_kind(wanted.kinds, vk::MEMORY_MAPPED, good) else {
            return Err(Error { code: vk::OUT_OF_MEMORY, what: "finding memory for a buffer".into() });
        };
        b.memory = self.allocate(wanted.size, memory_kind)?;
        let mut mapped = null_mut();
        // SAFETY: the memory is as big as the buffer wants it, of a kind that can be mapped, and only for it
        unsafe {
            check((d.fns.bind_buffer_memory)(d.handle, b.object, b.memory, 0), "vkBindBufferMemory")?;
            check((d.fns.map_memory)(d.handle, b.memory, 0, wanted.size, 0, &mut mapped), "vkMapMemory")?;
        }
        b.mapped = mapped.cast();
        Ok(())
    }

    /// The card has to be done with it.
    pub(super) fn drop_buffer(&self, b: Buffer) {
        let d = self.device();
        // SAFETY: the card is done with it, and callers forget it
        unsafe { d.destroy(d.fns.destroy_buffer, b.object) };
        self.free_memory(b.memory);
    }
}
