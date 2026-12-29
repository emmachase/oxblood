//! The images of a window on Wayland. The window decides when to draw, by the compositor's frame callbacks, so nothing
//! here may block: a window nobody sees gets its images back late or never.

use super::api as vk;
use super::gpu::{State, Texture};
use super::{Error, Gpu, check};

pub(super) struct Swap {
    chain: vk::Swapchain,
    /// It doesn't fit the window anymore
    pub(super) stale: bool,
    /// The image to paint next is ours already, because the last frame failed
    pub(super) held: Option<usize>,
    /// The next submission has to wait for that image
    pub(super) fresh: bool,
    /// By image: signaled when it's painted
    pub(super) painted: Vec<vk::Semaphore>,
    /// Shaders can read the images, for [`Step::Backdrop`](oxblood_core::Step)
    pub(super) readable: bool,
}

impl Default for Swap {
    fn default() -> Self {
        Self {
            chain: vk::Swapchain::NULL,
            stale: false,
            held: None,
            fresh: false,
            painted: Vec::new(),
            readable: true,
        }
    }
}

/// In nanoseconds. A tenth of a second, for a compositor that's busy
const PATIENCE: u64 = 100_000_000;

/// Mailbox never waits for a frame to be seen. With FIFO, which is the only one that always exists, some drivers do so
/// when presenting, and then forever if the window is hidden.
pub(super) fn choose_mode(offered: &[u32]) -> u32 {
    let wanted = [vk::PRESENT_MAILBOX, vk::PRESENT_IMMEDIATE];
    wanted.into_iter().find(|w| offered.contains(w)).unwrap_or(vk::PRESENT_FIFO)
}

/// BGRA, or RGBA, never one that ends in _SRGB, as colors are blended the way they are.
pub(super) fn choose_surface_format(offered: &[vk::SurfaceFormat]) -> Option<u32> {
    [vk::BGRA8, vk::RGBA8]
        .into_iter()
        .find(|&wanted| offered.iter().any(|f| (f.format == wanted || f.format == 0) && f.space == 0))
}

/// Premultiplied, opaque, or whatever the system does
pub(super) fn choose_alpha(offered: u32) -> u32 {
    [2, 1, 8].into_iter().find(|wanted| offered & wanted != 0).unwrap_or(4)
}

impl Gpu {
    pub(super) fn choose_format(&mut self) -> Result<(), Error> {
        let offered = self.device().surface_formats()?;
        self.format = choose_surface_format(&offered).ok_or(Error::new("finding a format for the window"))?;
        Ok(())
    }

    /// The functions for the swapchain, only with a window.
    fn swapchain_fns(&self) -> &vk::SwapchainFns {
        self.device().swapchain.as_ref().expect("only asked for with a window")
    }

    /// Makes the images in the renderer's size. Nothing may be on its way to the old ones.
    pub(super) fn make_swapchain(&mut self) -> Result<(), Error> {
        let d = self.device();
        let limits = d.surface_capabilities()?;
        let modes = d.present_modes()?;
        // One is shown, one waits, one is painted
        let mut images = limits.least_images.max(3);
        if limits.most_images != 0 {
            images = images.min(limits.most_images);
        }
        // Painted into, and for backdrops read by shaders
        let readable = limits.usages & vk::IMAGE_SAMPLED != 0;
        let info = vk::SwapchainCreateInfo {
            surface: d.surface_handle(),
            images,
            format: self.format,
            w: self.w.max(limits.least[0]).min(limits.most[0]),
            h: self.h.max(limits.least[1]).min(limits.most[1]),
            usage: if readable { vk::IMAGE_TARGET | vk::IMAGE_SAMPLED } else { vk::IMAGE_TARGET },
            transform: limits.transform,
            alpha: choose_alpha(limits.alphas),
            mode: choose_mode(&modes),
            old: self.swap.chain,
            ..vk::SwapchainCreateInfo::DEFAULT
        };
        // SAFETY: the surface and the old chain exist
        let made = unsafe { d.create(self.swapchain_fns().create_swapchain, &info, "vkCreateSwapchainKHR") };
        self.drop_swapchain();
        self.swap.readable = readable;
        self.swap.chain = made?;

        let d = self.device();
        // SAFETY: the function fills lists as `listed` wants it
        let objects = unsafe {
            super::device::listed("vkGetSwapchainImagesKHR", |n, to| {
                (self.swapchain_fns().get_images)(d.handle, self.swap.chain, n, to)
            })
        }?;
        for image in objects {
            let mut t = Texture {
                image,
                w: self.w,
                h: self.h,
                mips: 1,
                format: self.format,
                borrowed: true,
                ..Texture::default()
            };
            t.view = self.make_view(&t, vk::ImageSubresourceRange::DEFAULT)?;
            // From here on it's freed with the others
            let i = self.targets.len();
            self.targets.push(t);
            self.targets[i].framebuffer = self.make_framebuffer(t.view, t.format, t.w, t.h)?;
            if readable {
                let slot = self.take_slot()?;
                self.targets[i].slot = slot;
                self.describe(t.view, slot);
            }
            let painted = self.make_semaphore(false)?;
            self.swap.painted.push(painted);
        }
        // Only now, so that after a failure the next frame tries again
        self.swap.stale = false;
        Ok(())
    }

    /// The window's images and what belongs to them. The card has to be done with them.
    pub(super) fn drop_swapchain(&mut self) {
        if self.swap.chain == vk::Swapchain::NULL {
            return;
        }
        for t in std::mem::take(&mut self.targets) {
            self.free_texture(t);
            if t.slot != 0 {
                self.describe(self.nothing.view, t.slot);
                self.free_slots.push(t.slot);
            }
        }
        let painted = std::mem::take(&mut self.swap.painted);
        let d = self.device();
        // SAFETY: the card is done with them, and nobody knows them from now on
        unsafe {
            for semaphore in painted {
                d.destroy(d.fns.destroy_semaphore, semaphore);
            }
            d.destroy(self.swapchain_fns().destroy_swapchain, self.swap.chain);
        }
        self.swap.chain = vk::Swapchain::NULL;
        self.swap.held = None;
        self.swap.fresh = false;
    }

    fn remake_swapchain(&mut self) -> Result<(), Error> {
        self.swap.stale = true;
        let d = self.device();
        // Presenting isn't counted by any fence
        // SAFETY: there's only this thread
        check(unsafe { (d.fns.wait_idle)(d.handle) }, "vkDeviceWaitIdle")?;
        self.make_swapchain()
    }

    /// The image to paint next, `None` while the compositor has all of them.
    pub(super) fn take_image(&mut self) -> Result<Option<usize>, Error> {
        if self.swap.held.is_some() {
            return Ok(self.swap.held);
        }
        if self.swap.stale {
            self.remake_swapchain()?;
        }
        let mut result = self.acquire();
        if result.0 == vk::OUT_OF_DATE {
            self.remake_swapchain()?;
            result = self.acquire();
        }
        let (code, i) = result;
        if code == vk::TIMED_OUT || code == vk::NOT_READY {
            return Ok(None);
        }
        check(code, "vkAcquireNextImageKHR")?;
        if code == vk::SUBOPTIMAL {
            self.swap.stale = true;
        }
        self.swap.held = Some(i);
        self.swap.fresh = true;
        self.targets[i].state = State::New;
        Ok(Some(i))
    }

    /// The result and the image that goes with it
    fn acquire(&self) -> (i32, usize) {
        let d = self.device();
        let acquired = self.flights[self.flight].acquired;
        let mut i = 0;
        // SAFETY: the semaphore isn't signaled, as the frame that waited for it is done
        let result = unsafe {
            let acquire = self.swapchain_fns().acquire_next_image;
            acquire(d.handle, self.swap.chain, PATIENCE, acquired, vk::Fence::NULL, &mut i)
        };
        (result, i as usize)
    }

    /// Shows the image that was painted. False when the window changed in the meantime and didn't take it.
    pub(super) fn show_image(&mut self, i: usize) -> Result<bool, Error> {
        self.swap.held = None;
        let info = vk::PresentInfo {
            waits: &self.swap.painted[i],
            swapchains: &self.swap.chain,
            images: &(i as u32),
            ..vk::PresentInfo::DEFAULT
        };
        // SAFETY: all that `info` points at lives until the call returns, and the image is in the state for it
        let result = unsafe { (self.swapchain_fns().queue_present)(self.device().queue, &info) };
        if result == vk::SUBOPTIMAL || result == vk::OUT_OF_DATE {
            self.swap.stale = true;
        }
        if result == vk::OUT_OF_DATE {
            return Ok(false);
        }
        check(result, "vkQueuePresentKHR")?;
        Ok(true)
    }
}
