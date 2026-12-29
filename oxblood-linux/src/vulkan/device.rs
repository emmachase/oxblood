//! The instance and the device with their functions, and which card it is.

use std::ffi::{CStr, c_char, c_void};
use std::ptr::{from_mut, from_ref, null, null_mut};

use super::api as vk;
use super::debug::{Log, on_message};
use super::{Card, Error, check};
use crate::sys::Library;

/// A window on Wayland, a `wl_display` and a `wl_surface`. They exist as long as the renderer.
#[derive(Clone, Copy)]
pub(super) struct Window {
    pub(super) display: *mut c_void,
    pub(super) surface: *mut c_void,
}

const CHECKS: &CStr = c"VK_LAYER_KHRONOS_validation";
const NO_CARD: &str = "finding a graphics card with Vulkan 1.2 and descriptor indexing";

/// Asks for a list the way Vulkan does it: how many, then all of them. `ask` gives the result of the call.
///
/// # Safety
///
/// `ask` has to write the number to the first pointer and, unless it's null, no more entries than that to the second.
pub(super) unsafe fn listed<T: Copy>(
    what: &'static str,
    mut ask: impl FnMut(*mut u32, *mut T) -> i32,
) -> Result<Vec<T>, Error> {
    let mut count = 0;
    check(ask(&mut count, null_mut()), what)?;
    let mut list = Vec::with_capacity(count as usize);
    check(ask(&mut count, list.as_mut_ptr()), what)?;
    // SAFETY: there's room for as many as the first call said, and the second one says how many it wrote
    unsafe { list.set_len((count as usize).min(list.capacity())) };
    Ok(list)
}

/// The bytes until the zero.
fn text_of(bytes: &[u8]) -> &[u8] {
    bytes.split(|&b| b == 0).next().unwrap_or_default()
}

/// Vulkan, the surface of the window and the validation layer. Dropping it ends them.
pub(super) struct Instance {
    handle: vk::Instance,
    fns: vk::InstanceFns,
    surface: Option<(vk::SurfaceFns, vk::Surface)>,
    messenger: Option<(vk::Destroy<vk::Instance, vk::Messenger>, vk::Messenger)>,
}

impl Instance {
    /// With a `log` the validation layer writes to it, if there is one. It has to live longer than the instance.
    pub(super) fn open(window: Option<Window>, log: Option<&Log>) -> Result<Self, Error> {
        let library = Library::open(c"libvulkan.so.1");
        // SAFETY: that's its type. The library stays loaded until the program ends.
        let get =
            library.and_then(|l| unsafe { l.function::<vk::GetProcAddr<vk::Instance>>(c"vkGetInstanceProcAddr") });
        let Some(get) = get else {
            return Err(Error::new("loading libvulkan.so.1, which comes with the graphics driver,"));
        };
        let mut version = 0;
        // SAFETY: that's its type, it only writes the version, and it's found without an instance. Vulkan 1.0 has none.
        unsafe {
            type Ask = unsafe extern "C" fn(*mut u32) -> i32;
            if let Ok(ask) = vk::look_up::<_, Ask>(get, vk::Instance::NULL, c"vkEnumerateInstanceVersion") {
                ask(&mut version);
            }
        }
        if version < vk::API_1_2 {
            return Err(Error::new("Vulkan 1.2, which the graphics driver doesn't have,"));
        }
        // SAFETY: these functions are found without an instance
        let loader = unsafe { vk::LoaderFns::load(get, vk::Instance::NULL) }?;

        let log = log.filter(|_| {
            // SAFETY: the function fills lists as `listed` wants it
            let layers = unsafe {
                listed("vkEnumerateInstanceLayerProperties", |n, to| {
                    (loader.enumerate_instance_layer_properties)(n, to)
                })
            };
            layers.unwrap_or_default().iter().any(|l| text_of(&l.name) == CHECKS.to_bytes())
        });
        let mut extensions: Vec<*const c_char> = Vec::new();
        if window.is_some() {
            extensions.extend([c"VK_KHR_surface".as_ptr(), c"VK_KHR_wayland_surface".as_ptr()]);
        }
        if log.is_some() {
            extensions.push(c"VK_EXT_debug_utils".as_ptr());
        }
        let app = vk::ApplicationInfo { engine: c"oxblood".as_ptr(), ..vk::ApplicationInfo::DEFAULT };
        let info = vk::InstanceCreateInfo {
            app: &app,
            layer_count: log.is_some().into(),
            layers: &CHECKS.as_ptr(),
            extension_count: extensions.len() as u32,
            extensions: extensions.as_ptr(),
            ..vk::InstanceCreateInfo::DEFAULT
        };
        let mut handle = vk::Instance::NULL;
        // SAFETY: all that `info` points at lives until the call returns
        check(unsafe { (loader.create_instance)(&info, null(), &mut handle) }, "vkCreateInstance")?;
        // SAFETY: the instance was just made
        let fns = unsafe { vk::InstanceFns::load(get, handle) }?;
        let mut instance = Self { handle, fns, surface: None, messenger: None };
        if let Some(log) = log {
            instance.listen(get, log)?;
        }
        if let Some(window) = window {
            instance.make_surface(get, window)?;
        }
        Ok(instance)
    }

    fn listen(&mut self, get: vk::GetProcAddr<vk::Instance>, log: &Log) -> Result<(), Error> {
        type Create = vk::Create<vk::Instance, vk::MessengerCreateInfo, vk::Messenger>;
        // SAFETY: those are the types of the two functions, and the instance exists
        let (create, destroy) = unsafe {
            let create = vk::look_up::<_, Create>(get, self.handle, c"vkCreateDebugUtilsMessengerEXT");
            (create, vk::look_up(get, self.handle, c"vkDestroyDebugUtilsMessengerEXT"))
        };
        let (Ok(create), Ok(destroy)) = (create, destroy) else { return Ok(()) };
        let info = vk::MessengerCreateInfo {
            call: Some(on_message),
            data: from_ref(log).cast(),
            ..vk::MessengerCreateInfo::DEFAULT
        };
        let mut messenger = vk::Messenger::NULL;
        // SAFETY: the log lives longer than the instance, and with it the messenger
        check(unsafe { create(self.handle, &info, null(), &mut messenger) }, "vkCreateDebugUtilsMessengerEXT")?;
        self.messenger = Some((destroy, messenger));
        Ok(())
    }

    fn make_surface(&mut self, get: vk::GetProcAddr<vk::Instance>, window: Window) -> Result<(), Error> {
        // SAFETY: the instance exists
        let fns = unsafe { vk::SurfaceFns::load(get, self.handle) }?;
        let info = vk::WaylandSurfaceCreateInfo {
            display: window.display,
            surface: window.surface,
            ..vk::WaylandSurfaceCreateInfo::DEFAULT
        };
        let mut surface = vk::Surface::NULL;
        // SAFETY: whoever opened the renderer promised that the window's objects are what they should be
        let made = unsafe { (fns.create_wayland_surface)(self.handle, &info, null(), &mut surface) };
        check(made, "vkCreateWaylandSurfaceKHR")?;
        self.surface = Some((fns, surface));
        Ok(())
    }

    pub(super) fn is_checked(&self) -> bool {
        self.messenger.is_some()
    }

    /// The least a card has to be able to do.
    fn is_able(&self, card: vk::PhysicalDevice) -> bool {
        let mut second = vk::PhysicalDeviceVulkan12Features::DEFAULT;
        let mut first =
            vk::PhysicalDeviceFeatures2 { next: from_mut(&mut second).cast(), ..vk::PhysicalDeviceFeatures2::DEFAULT };
        // SAFETY: both structs say what they are, and the second lives as long as the first
        unsafe { (self.fns.get_physical_device_features2)(card, &mut first) };
        if first.on[vk::SAMPLED_IMAGE_ARRAY_DYNAMIC_INDEXING] == 0 || vk::NEEDED_1_2.iter().any(|&i| second.on[i] == 0)
        {
            return false;
        }
        if self.surface.is_none() {
            return true;
        }
        // SAFETY: the function fills lists as `listed` wants it
        let extensions = unsafe {
            listed("vkEnumerateDeviceExtensionProperties", |n, to| {
                (self.fns.enumerate_device_extension_properties)(card, null(), n, to)
            })
        };
        extensions.unwrap_or_default().iter().any(|e| text_of(&e.name) == b"VK_KHR_swapchain")
    }

    /// The first kind of queue that draws, and shows on the window.
    fn family_of(&self, card: vk::PhysicalDevice) -> Option<u32> {
        // SAFETY: the function fills lists as `listed` wants it
        let families = unsafe {
            listed("vkGetPhysicalDeviceQueueFamilyProperties", |n, to| {
                (self.fns.get_physical_device_queue_family_properties)(card, n, to);
                0
            })
        };
        let shows = |i: u32| {
            let Some((fns, surface)) = self.surface else { return true };
            let mut can = 0;
            // SAFETY: the surface is of this instance, and there is a family `i`
            unsafe { (fns.get_support)(card, i, surface, &mut can) };
            can != 0
        };
        let families = families.unwrap_or_default();
        (0..).zip(&families).find(|&(i, f)| f.flags & 1 != 0 && shows(i)).map(|(i, _)| i)
    }

    /// The card that fits `wish` best.
    pub(super) fn choose(&self, wish: Card) -> Result<Chosen, Error> {
        // SAFETY: the function fills lists as `listed` wants it
        let cards = unsafe {
            listed("vkEnumeratePhysicalDevices", |n, to| (self.fns.enumerate_physical_devices)(self.handle, n, to))
        };
        let mut best: Option<(u32, Chosen)> = None;
        for handle in cards.unwrap_or_default() {
            let mut about = vk::PhysicalDeviceProperties::DEFAULT;
            // SAFETY: the card is of this instance
            unsafe { (self.fns.get_physical_device_properties)(handle, &mut about) };
            let points = card_points(wish, about.device_type);
            if best.as_ref().is_some_and(|(most, _)| points <= *most)
                || about.api < vk::API_1_2
                || !self.is_able(handle)
            {
                continue;
            }
            let Some(family) = self.family_of(handle) else { continue };
            let chosen = Chosen {
                handle,
                family,
                name: String::from_utf8_lossy(text_of(&about.name)).into_owned(),
                is_software: about.device_type == vk::TYPE_CPU,
                most_pixels: about.limits.image_2d,
                ns_per_tick: about.limits.ns_per_tick,
            };
            best = Some((points, chosen));
        }
        best.map(|(_, chosen)| chosen).ok_or(Error::new(NO_CARD))
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        // SAFETY: the device, which was made from it, is gone by now, and nothing else was made
        unsafe {
            if let Some((fns, surface)) = self.surface {
                (fns.destroy_surface)(self.handle, surface, null());
            }
            if let Some((destroy, messenger)) = self.messenger {
                destroy(self.handle, messenger, null());
            }
            (self.fns.destroy_instance)(self.handle, null());
        }
    }
}

/// How well a kind of card fits what was asked for.
pub(super) fn card_points(card: Card, card_type: u32) -> u32 {
    match (card, card_type) {
        (Card::Software, vk::TYPE_CPU) => 9,
        (Card::Software, _) | (_, vk::TYPE_CPU) => 0,
        (Card::Saving, vk::TYPE_INTEGRATED) | (Card::Fast, vk::TYPE_DISCRETE) => 4,
        (_, vk::TYPE_INTEGRATED) | (Card::Display, vk::TYPE_DISCRETE) => 3,
        (Card::Saving, vk::TYPE_DISCRETE) | (_, vk::TYPE_VIRTUAL) => 2,
        _ => 1,
    }
}

/// A card and what's to know about it.
pub(super) struct Chosen {
    handle: vk::PhysicalDevice,
    family: u32,
    pub(super) name: String,
    pub(super) is_software: bool,
    most_pixels: u32,
    ns_per_tick: f32,
}

/// Dropping it waits for nothing, but ends the device and the instance.
pub(super) struct Device {
    pub(super) handle: vk::Device,
    pub(super) fns: vk::DeviceFns,
    /// Only with a window
    pub(super) swapchain: Option<vk::SwapchainFns>,
    pub(super) instance: Instance,
    card: vk::PhysicalDevice,
    pub(super) family: u32,
    pub(super) queue: vk::Queue,
    memory: vk::PhysicalDeviceMemoryProperties,
    /// The biggest side of a texture
    pub(super) most_pixels: u32,
    pub(super) ns_per_tick: f32,
}

impl Device {
    pub(super) fn open(instance: Instance, chosen: &Chosen) -> Result<Self, Error> {
        let mut second = vk::PhysicalDeviceVulkan12Features::DEFAULT;
        for i in vk::NEEDED_1_2 {
            second.on[i] = 1;
        }
        let mut first =
            vk::PhysicalDeviceFeatures2 { next: from_mut(&mut second).cast(), ..vk::PhysicalDeviceFeatures2::DEFAULT };
        first.on[vk::SAMPLED_IMAGE_ARRAY_DYNAMIC_INDEXING] = 1;
        let priority = 1.0;
        let queues = vk::DeviceQueueCreateInfo {
            family: chosen.family,
            priorities: &priority,
            ..vk::DeviceQueueCreateInfo::DEFAULT
        };
        let info = vk::DeviceCreateInfo {
            next: from_ref(&first).cast(),
            queues: &queues,
            extension_count: instance.surface.is_some().into(),
            extensions: &c"VK_KHR_swapchain".as_ptr(),
            ..vk::DeviceCreateInfo::DEFAULT
        };
        let mut handle = vk::Device::NULL;
        // SAFETY: all that `info` points at lives until the call returns
        let made = unsafe { (instance.fns.create_device)(chosen.handle, &info, null(), &mut handle) };
        check(made, "vkCreateDevice")?;

        let get = instance.fns.get_device_proc_addr;
        // SAFETY: the device was just made, and has the extension if there's a window
        let (fns, swapchain) = unsafe {
            let swapchain = instance.surface.map(|_| vk::SwapchainFns::load(get, handle));
            (vk::DeviceFns::load(get, handle)?, swapchain.transpose()?)
        };
        let mut queue = vk::Queue::NULL;
        let mut memory = vk::PhysicalDeviceMemoryProperties::DEFAULT;
        // SAFETY: the device was made with one queue of this family
        unsafe {
            (fns.get_queue)(handle, chosen.family, 0, &mut queue);
            (instance.fns.get_physical_device_memory_properties)(chosen.handle, &mut memory);
        }
        Ok(Self {
            handle,
            fns,
            swapchain,
            instance,
            card: chosen.handle,
            family: chosen.family,
            queue,
            memory,
            most_pixels: chosen.most_pixels,
            ns_per_tick: chosen.ns_per_tick,
        })
    }

    /// Makes one object, whose function is called `what`.
    ///
    /// # Safety
    ///
    /// `create` has to be of this device, and what `info` points at has to be what Vulkan wants there.
    pub(super) unsafe fn create<I, H: Default>(
        &self,
        create: vk::Create<vk::Device, I, H>,
        info: &I,
        what: &'static str,
    ) -> Result<H, Error> {
        let mut made = H::default();
        // SAFETY: the caller promises it
        check(unsafe { create(self.handle, info, null(), &mut made) }, what)?;
        Ok(made)
    }

    /// Does nothing for `NULL`.
    ///
    /// # Safety
    ///
    /// `destroy` has to be of this device, like the object, which nobody uses anymore, the card included.
    pub(super) unsafe fn destroy<H>(&self, destroy: vk::Destroy<vk::Device, H>, object: H) {
        // SAFETY: the caller promises it, and Vulkan ignores null
        unsafe { destroy(self.handle, object, null()) }
    }

    /// The kind of memory for something that can be in `kinds`, with `good` if there is one and with `must` in any case.
    pub(super) fn memory_kind(&self, kinds: u32, must: u32, good: u32) -> Option<u32> {
        [must | good, must].into_iter().find_map(|want| {
            (0..self.memory.count)
                .find(|&i| (kinds >> i) & 1 == 1 && self.memory.kinds[i as usize].flags & want == want)
        })
    }

    /// The functions for the window's surface, and that. Only with a window.
    fn surface(&self) -> &(vk::SurfaceFns, vk::Surface) {
        self.instance.surface.as_ref().expect("only asked for with a window")
    }

    pub(super) fn surface_handle(&self) -> vk::Surface {
        self.surface().1
    }

    pub(super) fn surface_formats(&self) -> Result<Vec<vk::SurfaceFormat>, Error> {
        let (fns, surface) = self.surface();
        // SAFETY: the function fills lists as `listed` wants it
        unsafe { listed("vkGetPhysicalDeviceSurfaceFormatsKHR", |n, to| (fns.get_formats)(self.card, *surface, n, to)) }
    }

    pub(super) fn present_modes(&self) -> Result<Vec<u32>, Error> {
        let (fns, surface) = self.surface();
        // SAFETY: the function fills lists as `listed` wants it
        unsafe {
            listed("vkGetPhysicalDeviceSurfacePresentModesKHR", |n, to| {
                (fns.get_present_modes)(self.card, *surface, n, to)
            })
        }
    }

    pub(super) fn surface_capabilities(&self) -> Result<vk::SurfaceCapabilities, Error> {
        let (fns, surface) = self.surface();
        let mut limits = vk::SurfaceCapabilities::DEFAULT;
        // SAFETY: the surface is of the card's instance
        let asked = unsafe { (fns.get_capabilities)(self.card, *surface, &mut limits) };
        check(asked, "vkGetPhysicalDeviceSurfaceCapabilitiesKHR")?;
        Ok(limits)
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        // SAFETY: the renderer drops it last, when everything made from it is gone
        unsafe { (self.fns.destroy_device)(self.handle, null()) }
    }
}
