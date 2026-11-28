#![allow(dead_code)]

use crate::maths::{Frustum, Mat4, Vec3};
use crate::render::character::CharVertex;
use crate::vulkan::allocator::{find_memory_type, BufferSlice, GpuBufferPool, StagingBuffer};
use crate::vulkan::ffi::*;
use crate::vulkan::loader::{VkDeviceFns, VkEntry, VkInstanceFns};
use crate::win32::Window;
use crate::world::atmosphere::{generate_simple_clouds_mesh, CLOUD_BASE_Y, CLOUD_TILE_SPAN};
use std::collections::HashMap;
use std::ffi::{c_char, c_void, CStr};

const MAX_FRAMES_IN_FLIGHT: usize = 2;
const STAGING_CAPACITY: u64 = 16 * 1024 * 1024;
const MAX_UPLOADS_PER_FRAME: usize = 10;
const MAX_UPLOAD_BYTES_PER_FRAME: u64 = 2 * 1024 * 1024;
const MAX_UI_VERTS: usize = 32_768;
const MAX_UI_INDICES: usize = 65_536;
const MAX_CHAR_VERTS: usize = 2048;
const MAX_CHAR_INDICES: usize = 4096;

#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct UiVertex {
    pub pos: [f32; 2],
    pub uv: [f32; 2],
    pub color: u32,
}

#[derive(Copy, Clone, Debug)]
pub struct UiDrawBatch {
    pub clip: [i32; 4],
    pub index_offset: u32,
    pub index_count: u32,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct FrameUbo {
    pub view_proj: Mat4,
    pub inv_view_proj: Mat4,
    pub camera_pos_time: [f32; 4],
    pub sun_dir_intensity: [f32; 4],
    pub moon_dir_intensity: [f32; 4],
    pub sun_color_mie_g: [f32; 4],
    pub moon_color_mie_str: [f32; 4],
    pub sky_zenith_star: [f32; 4],
    pub sky_horizon_purkinje: [f32; 4],
    pub sun_glow_fog_dens: [f32; 4],
    pub amb_sky_int: [f32; 4],
    pub amb_ground_exposure: [f32; 4],
    pub cloud_lit_water_lvl: [f32; 4],
    pub cloud_shadow_submerged: [f32; 4],
    pub cloud_silver_cam_sky: [f32; 4],
    pub grade_tint_flags: [f32; 4],
    pub screen_proj_params: [f32; 4],
    pub held_light_pos_radius: [f32; 4],
    pub held_light_color_fog_mul: [f32; 4],
    pub cloud_params: [f32; 4],
    pub quality_flags: [f32; 4],
    pub prev_view_proj: Mat4,
    pub inv_view_proj_unjittered: Mat4,
    pub taa_params: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone)]
struct SectionPush {
    origin_and_flag: [f32; 4],
}

pub struct PendingUpload {
    pub key: (i32, u8, i32),
    pub epoch: u64,
    pub opaque_verts: Vec<[u32; 3]>,
    pub opaque_indices: Vec<u32>,
    pub water_verts: Vec<[u32; 2]>,
    pub water_indices: Vec<u32>,
}

struct GpuSection {
    opaque: Option<GpuMeshPart>,
    water: Option<GpuMeshPart>,
    epoch: u64,
    min: Vec3,
    max: Vec3,
    origin: Vec3,
}

#[derive(Copy, Clone)]
struct GpuMeshPart {
    vbuf: BufferSlice,
    ibuf: BufferSlice,
    index_count: u32,
}

pub struct FrameRenderParams<'a> {
    pub ubo: FrameUbo,
    pub frustum: Frustum,
    pub camera_pos: Vec3,
    pub selection_block: Option<[i32; 3]>,
    pub char_verts: &'a [CharVertex],
    pub char_indices: &'a [u32],
    pub ui_verts: &'a [UiVertex],
    pub ui_indices: &'a [u32],
    pub ui_batches: &'a [UiDrawBatch],
    pub max_uploads_per_frame: usize,
}

#[derive(Copy, Clone, Default)]
pub struct FrameStats {
    pub visible_sections: usize,
    pub loaded_sections: usize,
    pub gpu_slabs: usize,
    pub gpu_used_mb: f32,
    pub vram_capacity_mb: f32,
}

#[derive(Copy, Clone)]
struct ImageResource {
    image: VkImage,
    memory: VkDeviceMemory,
    view: VkImageView,
}

impl ImageResource {
    fn empty() -> Self {
        Self { image: 0, memory: 0, view: 0 }
    }

    fn destroy(&mut self, dev: &VkDeviceFns, device: VkDevice) {
        unsafe {
            if self.view != 0 {
                (dev.vkDestroyImageView)(device, self.view, std::ptr::null());
                self.view = 0;
            }
            if self.image != 0 {
                (dev.vkDestroyImage)(device, self.image, std::ptr::null());
                self.image = 0;
            }
            if self.memory != 0 {
                (dev.vkFreeMemory)(device, self.memory, std::ptr::null());
                self.memory = 0;
            }
        }
    }
}

pub struct Renderer {
    _entry: VkEntry,
    inst_fns: VkInstanceFns,
    instance: VkInstance,
    surface: VkSurfaceKHR,
    physical_device: VkPhysicalDevice,
    device: VkDevice,
    dev_fns: VkDeviceFns,
    graphics_queue: VkQueue,
    graphics_family: u32,
    mem_props: VkPhysicalDeviceMemoryProperties,

    swapchain: VkSwapchainKHR,
    swapchain_format: i32,
    swapchain_is_srgb: bool,
    swapchain_extent: VkExtent2D,
    swapchain_images: Vec<VkImage>,
    swapchain_views: Vec<VkImageView>,

    hdr_color: ImageResource,
    scene_color_copy: ImageResource,
    scene_depth: ImageResource,
    depth_copy: ImageResource,
    taa_history: [ImageResource; 2],
    ui_atlas: ImageResource,
    msdf_atlas: ImageResource,
    block_atlas: ImageResource,
    linear_sampler: VkSampler,
    nearest_sampler: VkSampler,
    block_sampler: VkSampler,

    render_pass_opaque: VkRenderPass,
    render_pass_water: VkRenderPass,
    render_pass_taa: VkRenderPass,
    render_pass_post: VkRenderPass,

    fb_opaque: VkFramebuffer,
    fbs_taa: [VkFramebuffer; 2],
    fbs_post: Vec<VkFramebuffer>,

    desc_set_layout_ubo: VkDescriptorSetLayout,
    desc_set_layout_2tex: VkDescriptorSetLayout,
    desc_set_layout_1tex: VkDescriptorSetLayout,
    desc_set_layout_3tex: VkDescriptorSetLayout,
    desc_pool: VkDescriptorPool,
    ubo_sets: [VkDescriptorSet; MAX_FRAMES_IN_FLIGHT],
    water_cloud_tex_set: VkDescriptorSet,
    taa_tex_sets: [VkDescriptorSet; 2],
    post_tex_sets: [VkDescriptorSet; 2],
    ui_tex_set: VkDescriptorSet,
    block_tex_set: VkDescriptorSet,

    ubo_buffers: [VkBuffer; MAX_FRAMES_IN_FLIGHT],
    ubo_memories: [VkDeviceMemory; MAX_FRAMES_IN_FLIGHT],
    ubo_mapped: [*mut u8; MAX_FRAMES_IN_FLIGHT],

    ui_vb_buffers: [VkBuffer; MAX_FRAMES_IN_FLIGHT],
    ui_vb_memories: [VkDeviceMemory; MAX_FRAMES_IN_FLIGHT],
    ui_vb_mapped: [*mut u8; MAX_FRAMES_IN_FLIGHT],
    ui_ib_buffers: [VkBuffer; MAX_FRAMES_IN_FLIGHT],
    ui_ib_memories: [VkDeviceMemory; MAX_FRAMES_IN_FLIGHT],
    ui_ib_mapped: [*mut u8; MAX_FRAMES_IN_FLIGHT],

    char_vb_buffers: [VkBuffer; MAX_FRAMES_IN_FLIGHT],
    char_vb_memories: [VkDeviceMemory; MAX_FRAMES_IN_FLIGHT],
    char_vb_mapped: [*mut u8; MAX_FRAMES_IN_FLIGHT],
    char_ib_buffers: [VkBuffer; MAX_FRAMES_IN_FLIGHT],
    char_ib_memories: [VkDeviceMemory; MAX_FRAMES_IN_FLIGHT],
    char_ib_mapped: [*mut u8; MAX_FRAMES_IN_FLIGHT],

    layout_ubo_only: VkPipelineLayout,
    layout_push_ubo: VkPipelineLayout,
    layout_push_ubo_1tex: VkPipelineLayout,
    layout_ubo_2tex: VkPipelineLayout,
    layout_push_ubo_2tex: VkPipelineLayout,
    layout_ubo_3tex: VkPipelineLayout,
    layout_ui: VkPipelineLayout,

    pipe_sky: VkPipeline,
    pipe_terrain: VkPipeline,
    pipe_character: VkPipeline,
    pipe_selection: VkPipeline,
    pipe_water: VkPipeline,
    pipe_clouds: VkPipeline,
    pipe_taa: VkPipeline,
    pipe_post: VkPipeline,
    pipe_ui: VkPipeline,

    command_pool: VkCommandPool,
    command_buffers: [VkCommandBuffer; MAX_FRAMES_IN_FLIGHT],
    image_available_semaphores: [VkSemaphore; MAX_FRAMES_IN_FLIGHT],
    render_finished_semaphores: Vec<VkSemaphore>,
    in_flight_fences: [VkFence; MAX_FRAMES_IN_FLIGHT],
    frame_index: usize,
    taa_write_idx: usize,
    taa_reset_needed: bool,

    buffer_pool: GpuBufferPool,
    staging: [StagingBuffer; MAX_FRAMES_IN_FLIGHT],
    sections: HashMap<(i32, u8, i32), GpuSection>,
    scratch_opaque: Vec<(f32, GpuMeshPart, Vec3)>,
    scratch_water: Vec<(f32, GpuMeshPart, Vec3)>,
    scratch_copy_ops: Vec<(VkBuffer, VkBufferCopy)>,
    selection_vbuf: BufferSlice,
    selection_ibuf: BufferSlice,
    cloud_vbuf: BufferSlice,
    cloud_ibuf: BufferSlice,
    cloud_index_count: u32,
}

impl Renderer {
    pub fn new(window: &Window) -> Result<Self, String> {
        let entry = VkEntry::load()?;
        let instance = create_instance(&entry)?;
        let inst_fns = VkInstanceFns::load(&entry, instance)?;

        let surface = create_win32_surface(&inst_fns, instance, window)?;
        let (physical_device, graphics_family, mem_props) =
            pick_physical_device(&inst_fns, instance, surface)?;
        let (device, dev_fns, graphics_queue, aniso_supported) =
            create_logical_device(&inst_fns, physical_device, graphics_family)?;

        let command_pool = create_command_pool(&dev_fns, device, graphics_family)?;
        let command_buffers = allocate_command_buffers(&dev_fns, device, command_pool)?;

        let staging = [
            StagingBuffer::new(&dev_fns, device, &mem_props, STAGING_CAPACITY)?,
            StagingBuffer::new(&dev_fns, device, &mem_props, STAGING_CAPACITY)?,
        ];
        let mut buffer_pool = GpuBufferPool::new(mem_props);

        // Upload static geometry (unit selection box + periodic 3D voxel cloud cluster)
        let (selection_vbuf, selection_ibuf) =
            upload_selection_box_immediate(&dev_fns, device, graphics_queue, command_buffers[0], &mut buffer_pool, &mem_props)?;
        let cloud_mesh = generate_simple_clouds_mesh(0x4156_5231);
        let (cloud_vbuf, cloud_ibuf) = upload_static_mesh_immediate(
            &dev_fns,
            device,
            graphics_queue,
            command_buffers[0],
            &mut buffer_pool,
            &mem_props,
            slice_as_bytes(&cloud_mesh.verts),
            slice_as_bytes(&cloud_mesh.indices),
        )?;
        let cloud_index_count = cloud_mesh.indices.len() as u32;

        let linear_sampler = create_sampler(&dev_fns, device, VK_FILTER_LINEAR)?;
        let nearest_sampler = create_sampler(&dev_fns, device, VK_FILTER_NEAREST)?;
        let block_sampler = create_block_array_sampler(&dev_fns, device, aniso_supported)?;

        let ui_atlas_bytes = include_bytes!(concat!(env!("OUT_DIR"), "/item_atlas.bin"));
        let ui_atlas = upload_ui_atlas_immediate(
            &dev_fns,
            device,
            graphics_queue,
            command_buffers[0],
            &mem_props,
            256,
            192,
            ui_atlas_bytes,
        )?;
        let msdf_atlas_bytes = include_bytes!(concat!(env!("OUT_DIR"), "/msdf_font.bin"));
        let msdf_atlas = upload_ui_atlas_immediate(
            &dev_fns,
            device,
            graphics_queue,
            command_buffers[0],
            &mem_props,
            1024,
            1024,
            msdf_atlas_bytes,
        )?;
        let block_atlas_bytes = include_bytes!(concat!(env!("OUT_DIR"), "/block_atlas.bin"));
        let block_atlas = upload_block_atlas_array_immediate(
            &dev_fns,
            device,
            graphics_queue,
            command_buffers[0],
            &mem_props,
            block_atlas_bytes,
        )?;

        let (ubo_buffers, ubo_memories, ubo_mapped) =
            create_ubo_buffers(&dev_fns, device, &mem_props)?;

        let ui_vb_bytes = (MAX_UI_VERTS * std::mem::size_of::<UiVertex>()) as u64;
        let ui_ib_bytes = (MAX_UI_INDICES * std::mem::size_of::<u32>()) as u64;
        let (ui_vb_buffers, ui_vb_memories, ui_vb_mapped) = create_host_buffers(
            &dev_fns,
            device,
            &mem_props,
            ui_vb_bytes,
            VK_BUFFER_USAGE_VERTEX_BUFFER_BIT,
        )?;
        let (ui_ib_buffers, ui_ib_memories, ui_ib_mapped) = create_host_buffers(
            &dev_fns,
            device,
            &mem_props,
            ui_ib_bytes,
            VK_BUFFER_USAGE_INDEX_BUFFER_BIT,
        )?;

        let char_vb_bytes = (MAX_CHAR_VERTS * std::mem::size_of::<CharVertex>()) as u64;
        let char_ib_bytes = (MAX_CHAR_INDICES * std::mem::size_of::<u32>()) as u64;
        let (char_vb_buffers, char_vb_memories, char_vb_mapped) = create_host_buffers(
            &dev_fns,
            device,
            &mem_props,
            char_vb_bytes,
            VK_BUFFER_USAGE_VERTEX_BUFFER_BIT,
        )?;
        let (char_ib_buffers, char_ib_memories, char_ib_mapped) = create_host_buffers(
            &dev_fns,
            device,
            &mem_props,
            char_ib_bytes,
            VK_BUFFER_USAGE_INDEX_BUFFER_BIT,
        )?;

        let desc_set_layout_ubo = create_ubo_set_layout(&dev_fns, device)?;
        let desc_set_layout_2tex = create_2tex_set_layout(&dev_fns, device)?;
        let desc_set_layout_1tex = create_1tex_set_layout(&dev_fns, device)?;
        let desc_set_layout_3tex = create_3tex_set_layout(&dev_fns, device)?;
        let desc_pool = create_descriptor_pool(&dev_fns, device)?;
        let ubo_sets = alloc_ubo_sets(&dev_fns, device, desc_pool, desc_set_layout_ubo, &ubo_buffers)?;
        let water_cloud_tex_set = alloc_2tex_set(&dev_fns, device, desc_pool, desc_set_layout_2tex)?;
        let taa_tex_sets = [
            alloc_3tex_set(&dev_fns, device, desc_pool, desc_set_layout_3tex)?,
            alloc_3tex_set(&dev_fns, device, desc_pool, desc_set_layout_3tex)?,
        ];
        let post_tex_sets = [
            alloc_2tex_set(&dev_fns, device, desc_pool, desc_set_layout_2tex)?,
            alloc_2tex_set(&dev_fns, device, desc_pool, desc_set_layout_2tex)?,
        ];
        let ui_tex_set = alloc_2tex_set(&dev_fns, device, desc_pool, desc_set_layout_2tex)?;
        let block_tex_set = alloc_1tex_set(&dev_fns, device, desc_pool, desc_set_layout_1tex)?;
        update_2tex_set(
            &dev_fns,
            device,
            ui_tex_set,
            nearest_sampler,
            ui_atlas.view,
            linear_sampler,
            msdf_atlas.view,
        );
        update_1tex_set(&dev_fns, device, block_tex_set, block_sampler, block_atlas.view);

        let (layout_ubo_only, layout_push_ubo, layout_ubo_2tex, layout_push_ubo_2tex) =
            create_pipeline_layouts(&dev_fns, device, desc_set_layout_ubo, desc_set_layout_2tex)?;
        let layout_push_ubo_1tex =
            create_single_layout(&dev_fns, device, &[desc_set_layout_ubo, desc_set_layout_1tex], true)?;
        let layout_ubo_3tex =
            create_single_layout(&dev_fns, device, &[desc_set_layout_ubo, desc_set_layout_3tex], false)?;
        let layout_ui = create_single_layout(&dev_fns, device, &[desc_set_layout_2tex], true)?;

        let mut image_available_semaphores = [0; MAX_FRAMES_IN_FLIGHT];
        let mut in_flight_fences = [0; MAX_FRAMES_IN_FLIGHT];
        for i in 0..MAX_FRAMES_IN_FLIGHT {
            image_available_semaphores[i] = create_semaphore(&dev_fns, device)?;
            in_flight_fences[i] = create_fence(&dev_fns, device, true)?;
        }

        let mut renderer = Self {
            _entry: entry,
            inst_fns,
            instance,
            surface,
            physical_device,
            device,
            dev_fns,
            graphics_queue,
            graphics_family,
            mem_props,
            swapchain: 0,
            swapchain_format: VK_FORMAT_B8G8R8A8_UNORM,
            swapchain_is_srgb: false,
            swapchain_extent: VkExtent2D {
                width: window.state.width.max(1),
                height: window.state.height.max(1),
            },
            swapchain_images: Vec::new(),
            swapchain_views: Vec::new(),
            hdr_color: ImageResource::empty(),
            scene_color_copy: ImageResource::empty(),
            scene_depth: ImageResource::empty(),
            depth_copy: ImageResource::empty(),
            taa_history: [ImageResource::empty(), ImageResource::empty()],
            ui_atlas,
            msdf_atlas,
            block_atlas,
            linear_sampler,
            nearest_sampler,
            block_sampler,
            render_pass_opaque: 0,
            render_pass_water: 0,
            render_pass_taa: 0,
            render_pass_post: 0,
            fb_opaque: 0,
            fbs_taa: [0, 0],
            fbs_post: Vec::new(),
            desc_set_layout_ubo,
            desc_set_layout_2tex,
            desc_set_layout_1tex,
            desc_set_layout_3tex,
            desc_pool,
            ubo_sets,
            water_cloud_tex_set,
            taa_tex_sets,
            post_tex_sets,
            ui_tex_set,
            block_tex_set,
            ubo_buffers,
            ubo_memories,
            ubo_mapped,
            ui_vb_buffers,
            ui_vb_memories,
            ui_vb_mapped,
            ui_ib_buffers,
            ui_ib_memories,
            ui_ib_mapped,
            char_vb_buffers,
            char_vb_memories,
            char_vb_mapped,
            char_ib_buffers,
            char_ib_memories,
            char_ib_mapped,
            layout_ubo_only,
            layout_push_ubo,
            layout_push_ubo_1tex,
            layout_ubo_2tex,
            layout_push_ubo_2tex,
            layout_ubo_3tex,
            layout_ui,
            pipe_sky: 0,
            pipe_terrain: 0,
            pipe_character: 0,
            pipe_selection: 0,
            pipe_water: 0,
            pipe_clouds: 0,
            pipe_taa: 0,
            pipe_post: 0,
            pipe_ui: 0,
            command_pool,
            command_buffers,
            image_available_semaphores,
            render_finished_semaphores: Vec::new(),
            in_flight_fences,
            frame_index: 0,
            taa_write_idx: 0,
            taa_reset_needed: true,
            buffer_pool,
            staging,
            sections: HashMap::new(),
            scratch_opaque: Vec::with_capacity(1024),
            scratch_water: Vec::with_capacity(512),
            scratch_copy_ops: Vec::with_capacity(64),
            selection_vbuf,
            selection_ibuf,
            cloud_vbuf,
            cloud_ibuf,
            cloud_index_count,
        };

        renderer.recreate_swapchain(window.state.width, window.state.height)?;
        Ok(renderer)
    }

    pub fn swapchain_is_srgb(&self) -> bool {
        self.swapchain_is_srgb
    }

    pub fn extent(&self) -> (u32, u32) {
        (self.swapchain_extent.width, self.swapchain_extent.height)
    }

    pub fn clear_sections(&mut self) {
        unsafe {
            (self.dev_fns.vkDeviceWaitIdle)(self.device);
        }
        self.taa_reset_needed = true;
        let drained: Vec<_> = self.sections.drain().collect();
        for (_, sec) in drained {
            if let Some(m) = sec.opaque {
                self.buffer_pool.defer_free(0, m.vbuf);
                self.buffer_pool.defer_free(0, m.ibuf);
            }
            if let Some(m) = sec.water {
                self.buffer_pool.defer_free(0, m.vbuf);
                self.buffer_pool.defer_free(0, m.ibuf);
            }
        }
        self.buffer_pool.recycle_frame(&self.dev_fns, self.device, 0);
        self.buffer_pool.recycle_frame(&self.dev_fns, self.device, 1);
        self.buffer_pool.reclaim_empty_slabs(&self.dev_fns, self.device, 0);
    }

    pub fn unload_section(&mut self, key: (i32, u8, i32)) {
        if let Some(old) = self.sections.remove(&key) {
            let defer_slot = self.frame_index ^ 1;
            if let Some(m) = old.opaque {
                self.buffer_pool.defer_free(defer_slot, m.vbuf);
                self.buffer_pool.defer_free(defer_slot, m.ibuf);
            }
            if let Some(m) = old.water {
                self.buffer_pool.defer_free(defer_slot, m.vbuf);
                self.buffer_pool.defer_free(defer_slot, m.ibuf);
            }
        }
    }

    pub fn recreate_swapchain(&mut self, req_w: u32, req_h: u32) -> Result<(), String> {
        if req_w == 0 || req_h == 0 {
            return Ok(());
        }
        unsafe { (self.dev_fns.vkDeviceWaitIdle)(self.device) };

        self.destroy_swapchain_dependent();

        let mut caps = VkSurfaceCapabilitiesKHR::default();
        let res = unsafe {
            (self.inst_fns.vkGetPhysicalDeviceSurfaceCapabilitiesKHR)(
                self.physical_device,
                self.surface,
                &mut caps,
            )
        };
        if res != VK_SUCCESS {
            return Err(format!("vkGetPhysicalDeviceSurfaceCapabilitiesKHR failed: {res}"));
        }

        let extent = if caps.currentExtent.width != u32::MAX {
            caps.currentExtent
        } else {
            VkExtent2D {
                width: req_w.clamp(caps.minImageExtent.width, caps.maxImageExtent.width),
                height: req_h.clamp(caps.minImageExtent.height, caps.maxImageExtent.height),
            }
        };
        if extent.width == 0 || extent.height == 0 {
            return Ok(());
        }
        self.swapchain_extent = extent;

        let mut fmt_count = 0u32;
        unsafe {
            (self.inst_fns.vkGetPhysicalDeviceSurfaceFormatsKHR)(
                self.physical_device,
                self.surface,
                &mut fmt_count,
                std::ptr::null_mut(),
            );
        }
        let mut formats = vec![VkSurfaceFormatKHR::default(); fmt_count as usize];
        unsafe {
            (self.inst_fns.vkGetPhysicalDeviceSurfaceFormatsKHR)(
                self.physical_device,
                self.surface,
                &mut fmt_count,
                formats.as_mut_ptr(),
            );
        }

        let chosen_fmt = pick_surface_format(&formats);
        self.swapchain_format = chosen_fmt.format;
        self.swapchain_is_srgb = chosen_fmt.format == VK_FORMAT_B8G8R8A8_SRGB
            || chosen_fmt.format == VK_FORMAT_R8G8B8A8_SRGB;

        let mut mode_count = 0u32;
        unsafe {
            (self.inst_fns.vkGetPhysicalDeviceSurfacePresentModesKHR)(
                self.physical_device,
                self.surface,
                &mut mode_count,
                std::ptr::null_mut(),
            );
        }
        let mut modes = vec![VK_PRESENT_MODE_FIFO_KHR; mode_count as usize];
        unsafe {
            (self.inst_fns.vkGetPhysicalDeviceSurfacePresentModesKHR)(
                self.physical_device,
                self.surface,
                &mut mode_count,
                modes.as_mut_ptr(),
            );
        }
        let present_mode = if modes.contains(&VK_PRESENT_MODE_MAILBOX_KHR) {
            VK_PRESENT_MODE_MAILBOX_KHR
        } else if modes.contains(&VK_PRESENT_MODE_IMMEDIATE_KHR) {
            VK_PRESENT_MODE_IMMEDIATE_KHR
        } else {
            VK_PRESENT_MODE_FIFO_KHR
        };

        let mut image_count = caps.minImageCount + 1;
        if caps.maxImageCount > 0 && image_count > caps.maxImageCount {
            image_count = caps.maxImageCount;
        }

        let sc_info = VkSwapchainCreateInfoKHR {
            sType: VK_STRUCTURE_TYPE_SWAPCHAIN_CREATE_INFO_KHR,
            pNext: std::ptr::null(),
            flags: 0,
            surface: self.surface,
            minImageCount: image_count,
            imageFormat: chosen_fmt.format,
            imageColorSpace: chosen_fmt.colorSpace,
            imageExtent: extent,
            imageArrayLayers: 1,
            imageUsage: VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT,
            imageSharingMode: VK_SHARING_MODE_EXCLUSIVE,
            queueFamilyIndexCount: 0,
            pQueueFamilyIndices: std::ptr::null(),
            preTransform: if (caps.supportedTransforms & VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR) != 0 {
                VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR
            } else {
                caps.currentTransform
            },
            compositeAlpha: VK_COMPOSITE_ALPHA_OPAQUE_BIT_KHR,
            presentMode: present_mode,
            clipped: VK_TRUE,
            oldSwapchain: 0,
        };

        let res = unsafe {
            (self.dev_fns.vkCreateSwapchainKHR)(
                self.device,
                &sc_info,
                std::ptr::null(),
                &mut self.swapchain,
            )
        };
        if res != VK_SUCCESS {
            return Err(format!("vkCreateSwapchainKHR failed: {res}"));
        }

        let mut sc_img_count = 0u32;
        unsafe {
            (self.dev_fns.vkGetSwapchainImagesKHR)(
                self.device,
                self.swapchain,
                &mut sc_img_count,
                std::ptr::null_mut(),
            );
        }
        self.swapchain_images = vec![0; sc_img_count as usize];
        unsafe {
            (self.dev_fns.vkGetSwapchainImagesKHR)(
                self.device,
                self.swapchain,
                &mut sc_img_count,
                self.swapchain_images.as_mut_ptr(),
            );
        }

        self.swapchain_views.clear();
        for &img in &self.swapchain_images {
            self.swapchain_views.push(create_image_view(
                &self.dev_fns,
                self.device,
                img,
                self.swapchain_format,
                VK_IMAGE_ASPECT_COLOR_BIT,
            )?);
        }

        self.render_finished_semaphores.clear();
        for _ in 0..self.swapchain_images.len() {
            self.render_finished_semaphores
                .push(create_semaphore(&self.dev_fns, self.device)?);
        }

        // Create HDR & depth render targets
        self.hdr_color = create_image_resource(
            &self.dev_fns,
            self.device,
            &self.mem_props,
            extent,
            VK_FORMAT_R16G16B16A16_SFLOAT,
            VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT
                | VK_IMAGE_USAGE_SAMPLED_BIT
                | VK_IMAGE_USAGE_TRANSFER_SRC_BIT,
            VK_IMAGE_ASPECT_COLOR_BIT,
        )?;
        self.scene_color_copy = create_image_resource(
            &self.dev_fns,
            self.device,
            &self.mem_props,
            extent,
            VK_FORMAT_R16G16B16A16_SFLOAT,
            VK_IMAGE_USAGE_SAMPLED_BIT | VK_IMAGE_USAGE_TRANSFER_DST_BIT,
            VK_IMAGE_ASPECT_COLOR_BIT,
        )?;
        self.scene_depth = create_image_resource(
            &self.dev_fns,
            self.device,
            &self.mem_props,
            extent,
            VK_FORMAT_D32_SFLOAT,
            VK_IMAGE_USAGE_DEPTH_STENCIL_ATTACHMENT_BIT | VK_IMAGE_USAGE_TRANSFER_SRC_BIT,
            VK_IMAGE_ASPECT_DEPTH_BIT,
        )?;
        self.depth_copy = create_image_resource(
            &self.dev_fns,
            self.device,
            &self.mem_props,
            extent,
            VK_FORMAT_D32_SFLOAT,
            VK_IMAGE_USAGE_SAMPLED_BIT | VK_IMAGE_USAGE_TRANSFER_DST_BIT,
            VK_IMAGE_ASPECT_DEPTH_BIT,
        )?;
        self.taa_history = [
            create_image_resource(
                &self.dev_fns,
                self.device,
                &self.mem_props,
                extent,
                VK_FORMAT_R16G16B16A16_SFLOAT,
                VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT | VK_IMAGE_USAGE_SAMPLED_BIT,
                VK_IMAGE_ASPECT_COLOR_BIT,
            )?,
            create_image_resource(
                &self.dev_fns,
                self.device,
                &self.mem_props,
                extent,
                VK_FORMAT_R16G16B16A16_SFLOAT,
                VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT | VK_IMAGE_USAGE_SAMPLED_BIT,
                VK_IMAGE_ASPECT_COLOR_BIT,
            )?,
        ];
        init_images_shader_read_immediate(
            &self.dev_fns,
            self.device,
            self.graphics_queue,
            self.command_buffers[0],
            &[self.taa_history[0].image, self.taa_history[1].image],
        )?;
        self.taa_write_idx = 0;
        self.taa_reset_needed = true;

        update_2tex_set(
            &self.dev_fns,
            self.device,
            self.water_cloud_tex_set,
            self.linear_sampler,
            self.scene_color_copy.view,
            self.nearest_sampler,
            self.depth_copy.view,
        );
        update_3tex_set(
            &self.dev_fns,
            self.device,
            self.taa_tex_sets[0],
            self.linear_sampler,
            self.hdr_color.view,
            self.linear_sampler,
            self.taa_history[1].view,
            self.nearest_sampler,
            self.depth_copy.view,
        );
        update_3tex_set(
            &self.dev_fns,
            self.device,
            self.taa_tex_sets[1],
            self.linear_sampler,
            self.hdr_color.view,
            self.linear_sampler,
            self.taa_history[0].view,
            self.nearest_sampler,
            self.depth_copy.view,
        );
        update_2tex_set(
            &self.dev_fns,
            self.device,
            self.post_tex_sets[0],
            self.linear_sampler,
            self.taa_history[0].view,
            self.nearest_sampler,
            self.depth_copy.view,
        );
        update_2tex_set(
            &self.dev_fns,
            self.device,
            self.post_tex_sets[1],
            self.linear_sampler,
            self.taa_history[1].view,
            self.nearest_sampler,
            self.depth_copy.view,
        );

        self.render_pass_opaque = create_color_depth_render_pass(&self.dev_fns, self.device, true)?;
        self.render_pass_water = create_color_depth_render_pass(&self.dev_fns, self.device, false)?;
        self.render_pass_taa = create_taa_render_pass(&self.dev_fns, self.device)?;
        self.render_pass_post =
            create_present_render_pass(&self.dev_fns, self.device, self.swapchain_format)?;

        self.fb_opaque = create_framebuffer(
            &self.dev_fns,
            self.device,
            self.render_pass_opaque,
            &[self.hdr_color.view, self.scene_depth.view],
            extent,
        )?;
        self.fbs_taa = [
            create_framebuffer(
                &self.dev_fns,
                self.device,
                self.render_pass_taa,
                &[self.taa_history[0].view],
                extent,
            )?,
            create_framebuffer(
                &self.dev_fns,
                self.device,
                self.render_pass_taa,
                &[self.taa_history[1].view],
                extent,
            )?,
        ];
        self.fbs_post.clear();
        for &view in &self.swapchain_views {
            self.fbs_post.push(create_framebuffer(
                &self.dev_fns,
                self.device,
                self.render_pass_post,
                &[view],
                extent,
            )?);
        }

        self.create_pipelines()?;
        Ok(())
    }

    pub fn render_frame(
        &mut self,
        params: &FrameRenderParams<'_>,
        pending_uploads: &mut Vec<PendingUpload>,
    ) -> Result<Option<FrameStats>, String> {
        if self.swapchain_extent.width == 0 || self.swapchain_extent.height == 0 || self.swapchain == 0 {
            return Ok(None);
        }

        let fi = self.frame_index;
        let fence = self.in_flight_fences[fi];
        unsafe {
            (self.dev_fns.vkWaitForFences)(self.device, 1, &fence, VK_TRUE, u64::MAX);
        }

        // Now GPU finished fi: safely recycle deferred sub-allocations, reclaim unused slabs, and reset staging
        self.buffer_pool.recycle_frame(&self.dev_fns, self.device, fi);
        self.staging[fi].reset();

        let mut image_index = 0u32;
        let acq = unsafe {
            (self.dev_fns.vkAcquireNextImageKHR)(
                self.device,
                self.swapchain,
                u64::MAX,
                self.image_available_semaphores[fi],
                0,
                &mut image_index,
            )
        };
        if acq == VK_ERROR_OUT_OF_DATE_KHR {
            return Ok(None);
        } else if acq != VK_SUCCESS && acq != VK_SUBOPTIMAL_KHR {
            return Err(format!("vkAcquireNextImageKHR failed: {acq}"));
        }

        let mut ubo = params.ubo;
        if self.taa_reset_needed {
            ubo.taa_params[2] = 0.0;
        }
        unsafe {
            (self.dev_fns.vkResetFences)(self.device, 1, &fence);
            std::ptr::copy_nonoverlapping(
                &ubo as *const FrameUbo as *const u8,
                self.ubo_mapped[fi],
                std::mem::size_of::<FrameUbo>(),
            );
        }

        let cmd = self.command_buffers[fi];
        unsafe {
            (self.dev_fns.vkResetCommandBuffer)(cmd, 0);
            let begin_info = VkCommandBufferBeginInfo {
                sType: VK_STRUCTURE_TYPE_COMMAND_BUFFER_BEGIN_INFO,
                pNext: std::ptr::null(),
                flags: VK_COMMAND_BUFFER_USAGE_ONE_TIME_SUBMIT_BIT,
                pInheritanceInfo: std::ptr::null(),
            };
            (self.dev_fns.vkBeginCommandBuffer)(cmd, &begin_info);
        }

        // 0. Budgeted GPU mesh uploads
        self.record_budgeted_uploads(
            cmd,
            fi,
            params.camera_pos,
            params.max_uploads_per_frame,
            pending_uploads,
        )?;

        let viewport = VkViewport {
            x: 0.0,
            y: 0.0,
            width: self.swapchain_extent.width as f32,
            height: self.swapchain_extent.height as f32,
            minDepth: 0.0,
            maxDepth: 1.0,
        };
        let scissor = VkRect2D {
            offset: VkOffset2D { x: 0, y: 0 },
            extent: self.swapchain_extent,
        };
        unsafe {
            (self.dev_fns.vkCmdSetViewport)(cmd, 0, 1, &viewport);
            (self.dev_fns.vkCmdSetScissor)(cmd, 0, 1, &scissor);
        }

        // Collect frustum-visible sections sorted front-to-back for opaque, back-to-front for water
        // into pre-allocated scratch buffers (zero per-frame heap alloc/free).
        self.scratch_opaque.clear();
        self.scratch_water.clear();
        for sec in self.sections.values() {
            if !params.frustum.intersects_aabb(sec.min, sec.max) {
                continue;
            }
            let center = (sec.min + sec.max) * 0.5;
            let d2 = (center - params.camera_pos).length_sq();
            if let Some(m) = sec.opaque {
                self.scratch_opaque.push((d2, m, sec.origin));
            }
            if let Some(m) = sec.water {
                self.scratch_water.push((d2, m, sec.origin));
            }
        }
        self.scratch_opaque.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        self.scratch_water.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));

        // 1. Opaque Pass: Sky -> Terrain -> Selection Wireframe
        let clear_vals = [
            VkClearValue {
                color: VkClearColorValue {
                    float32: [0.0, 0.0, 0.0, 1.0],
                },
            },
            VkClearValue {
                depthStencil: VkClearDepthStencilValue {
                    depth: 0.0,
                    stencil: 0,
                },
            },
        ];
        let rp_opaque = VkRenderPassBeginInfo {
            sType: VK_STRUCTURE_TYPE_RENDER_PASS_BEGIN_INFO,
            pNext: std::ptr::null(),
            renderPass: self.render_pass_opaque,
            framebuffer: self.fb_opaque,
            renderArea: scissor,
            clearValueCount: 2,
            pClearValues: clear_vals.as_ptr(),
        };
        unsafe {
            (self.dev_fns.vkCmdBeginRenderPass)(cmd, &rp_opaque, VK_SUBPASS_CONTENTS_INLINE);

            // Sky dome
            (self.dev_fns.vkCmdBindPipeline)(cmd, VK_PIPELINE_BIND_POINT_GRAPHICS, self.pipe_sky);
            (self.dev_fns.vkCmdBindDescriptorSets)(
                cmd,
                VK_PIPELINE_BIND_POINT_GRAPHICS,
                self.layout_ubo_only,
                0,
                1,
                &self.ubo_sets[fi],
                0,
                std::ptr::null(),
            );
            (self.dev_fns.vkCmdDraw)(cmd, 3, 1, 0, 0);

            // Opaque terrain & foliage
            (self.dev_fns.vkCmdBindPipeline)(cmd, VK_PIPELINE_BIND_POINT_GRAPHICS, self.pipe_terrain);
            let ter_sets = [self.ubo_sets[fi], self.block_tex_set];
            (self.dev_fns.vkCmdBindDescriptorSets)(
                cmd,
                VK_PIPELINE_BIND_POINT_GRAPHICS,
                self.layout_push_ubo_1tex,
                0,
                2,
                ter_sets.as_ptr(),
                0,
                std::ptr::null(),
            );
            for &(_, m, origin) in &self.scratch_opaque {
                (self.dev_fns.vkCmdBindVertexBuffers)(cmd, 0, 1, &m.vbuf.buffer, &m.vbuf.offset);
                (self.dev_fns.vkCmdBindIndexBuffer)(cmd, m.ibuf.buffer, m.ibuf.offset, VK_INDEX_TYPE_UINT32);
                let push = SectionPush {
                    origin_and_flag: [origin.x, origin.y, origin.z, 0.0],
                };
                (self.dev_fns.vkCmdPushConstants)(
                    cmd,
                    self.layout_push_ubo_1tex,
                    VK_SHADER_STAGE_VERTEX_BIT | VK_SHADER_STAGE_FRAGMENT_BIT,
                    0,
                    16,
                    &push as *const SectionPush as *const c_void,
                );
                (self.dev_fns.vkCmdDrawIndexed)(cmd, m.index_count, 1, 0, 0, 0);
            }

            // 3D voxelized cumulus clouds (rendered inside OpaquePass for natural depth occlusion)
            (self.dev_fns.vkCmdBindPipeline)(cmd, VK_PIPELINE_BIND_POINT_GRAPHICS, self.pipe_clouds);
            (self.dev_fns.vkCmdBindDescriptorSets)(
                cmd,
                VK_PIPELINE_BIND_POINT_GRAPHICS,
                self.layout_push_ubo,
                0,
                1,
                &self.ubo_sets[fi],
                0,
                std::ptr::null(),
            );
            (self.dev_fns.vkCmdBindVertexBuffers)(cmd, 0, 1, &self.cloud_vbuf.buffer, &self.cloud_vbuf.offset);
            (self.dev_fns.vkCmdBindIndexBuffer)(cmd, self.cloud_ibuf.buffer, self.cloud_ibuf.offset, VK_INDEX_TYPE_UINT32);
            let wind_x = params.ubo.camera_pos_time[3] * 3.8;
            let wind_z = params.ubo.camera_pos_time[3] * 1.4;
            let fade_end = params.ubo.cloud_params[1];
            let k = (fade_end / CLOUD_TILE_SPAN).ceil().max(1.0) as i32;
            let tile_cx = ((params.camera_pos.x - wind_x) / CLOUD_TILE_SPAN).floor() as i32;
            let tile_cz = ((params.camera_pos.z - wind_z) / CLOUD_TILE_SPAN).floor() as i32;
            let max_r2 = (fade_end + 48.0) * (fade_end + 48.0);
            for tz in -k..=k {
                for tx in -k..=k {
                    let ox = (tile_cx + tx) as f32 * CLOUD_TILE_SPAN + wind_x;
                    let oz = (tile_cz + tz) as f32 * CLOUD_TILE_SPAN + wind_z;
                    let near_x = params.camera_pos.x.clamp(ox, ox + CLOUD_TILE_SPAN);
                    let near_z = params.camera_pos.z.clamp(oz, oz + CLOUD_TILE_SPAN);
                    let dx = near_x - params.camera_pos.x;
                    let dz = near_z - params.camera_pos.z;
                    if dx * dx + dz * dz > max_r2 {
                        continue;
                    }
                    let push = SectionPush {
                        origin_and_flag: [ox, CLOUD_BASE_Y, oz, 0.0],
                    };
                    (self.dev_fns.vkCmdPushConstants)(
                        cmd,
                        self.layout_push_ubo,
                        VK_SHADER_STAGE_VERTEX_BIT | VK_SHADER_STAGE_FRAGMENT_BIT,
                        0,
                        16,
                        &push as *const SectionPush as *const c_void,
                    );
                    (self.dev_fns.vkCmdDrawIndexed)(cmd, self.cloud_index_count, 1, 0, 0, 0);
                }
            }

            // 3rd-person Cloaked Explorer character mesh
            if !params.char_verts.is_empty() && !params.char_indices.is_empty() {
                let cv_cnt = params.char_verts.len().min(MAX_CHAR_VERTS);
                let ci_cnt = params.char_indices.len().min(MAX_CHAR_INDICES);
                let vbytes = slice_as_bytes(&params.char_verts[..cv_cnt]);
                let ibytes = slice_as_bytes(&params.char_indices[..ci_cnt]);
                std::ptr::copy_nonoverlapping(vbytes.as_ptr(), self.char_vb_mapped[fi], vbytes.len());
                std::ptr::copy_nonoverlapping(ibytes.as_ptr(), self.char_ib_mapped[fi], ibytes.len());
                (self.dev_fns.vkCmdBindPipeline)(cmd, VK_PIPELINE_BIND_POINT_GRAPHICS, self.pipe_character);
                (self.dev_fns.vkCmdBindDescriptorSets)(
                    cmd,
                    VK_PIPELINE_BIND_POINT_GRAPHICS,
                    self.layout_ubo_only,
                    0,
                    1,
                    &self.ubo_sets[fi],
                    0,
                    std::ptr::null(),
                );
                let zero_off = 0u64;
                (self.dev_fns.vkCmdBindVertexBuffers)(cmd, 0, 1, &self.char_vb_buffers[fi], &zero_off);
                (self.dev_fns.vkCmdBindIndexBuffer)(cmd, self.char_ib_buffers[fi], 0, VK_INDEX_TYPE_UINT32);
                (self.dev_fns.vkCmdDrawIndexed)(cmd, ci_cnt as u32, 1, 0, 0, 0);
            }

            // Target block wireframe highlight
            if let Some(blk) = params.selection_block {
                (self.dev_fns.vkCmdBindPipeline)(cmd, VK_PIPELINE_BIND_POINT_GRAPHICS, self.pipe_selection);
                (self.dev_fns.vkCmdBindDescriptorSets)(
                    cmd,
                    VK_PIPELINE_BIND_POINT_GRAPHICS,
                    self.layout_push_ubo,
                    0,
                    1,
                    &self.ubo_sets[fi],
                    0,
                    std::ptr::null(),
                );
                (self.dev_fns.vkCmdBindVertexBuffers)(
                    cmd,
                    0,
                    1,
                    &self.selection_vbuf.buffer,
                    &self.selection_vbuf.offset,
                );
                (self.dev_fns.vkCmdBindIndexBuffer)(
                    cmd,
                    self.selection_ibuf.buffer,
                    self.selection_ibuf.offset,
                    VK_INDEX_TYPE_UINT32,
                );
                let push = SectionPush {
                    origin_and_flag: [blk[0] as f32, blk[1] as f32, blk[2] as f32, 1.0],
                };
                (self.dev_fns.vkCmdPushConstants)(
                    cmd,
                    self.layout_push_ubo,
                    VK_SHADER_STAGE_VERTEX_BIT | VK_SHADER_STAGE_FRAGMENT_BIT,
                    0,
                    16,
                    &push as *const SectionPush as *const c_void,
                );
                (self.dev_fns.vkCmdDrawIndexed)(cmd, 24, 1, 0, 0, 0);
            }

            (self.dev_fns.vkCmdEndRenderPass)(cmd);
        }

        // 2. Copy hdr_color -> scene_color_copy and scene_depth -> depth_copy for WaterPass
        self.record_copy_color_and_depth(cmd);

        // 3. WaterPass (draws water surface, updates scene_depth)
        let rp_water = VkRenderPassBeginInfo {
            sType: VK_STRUCTURE_TYPE_RENDER_PASS_BEGIN_INFO,
            pNext: std::ptr::null(),
            renderPass: self.render_pass_water,
            framebuffer: self.fb_opaque,
            renderArea: scissor,
            clearValueCount: 0,
            pClearValues: std::ptr::null(),
        };
        unsafe {
            (self.dev_fns.vkCmdBeginRenderPass)(cmd, &rp_water, VK_SUBPASS_CONTENTS_INLINE);
            if !self.scratch_water.is_empty() {
                (self.dev_fns.vkCmdBindPipeline)(cmd, VK_PIPELINE_BIND_POINT_GRAPHICS, self.pipe_water);
                let sets = [self.ubo_sets[fi], self.water_cloud_tex_set];
                (self.dev_fns.vkCmdBindDescriptorSets)(
                    cmd,
                    VK_PIPELINE_BIND_POINT_GRAPHICS,
                    self.layout_push_ubo_2tex,
                    0,
                    2,
                    sets.as_ptr(),
                    0,
                    std::ptr::null(),
                );
                for &(_, m, origin) in &self.scratch_water {
                    (self.dev_fns.vkCmdBindVertexBuffers)(cmd, 0, 1, &m.vbuf.buffer, &m.vbuf.offset);
                    (self.dev_fns.vkCmdBindIndexBuffer)(cmd, m.ibuf.buffer, m.ibuf.offset, VK_INDEX_TYPE_UINT32);
                    let push = SectionPush {
                        origin_and_flag: [origin.x, origin.y, origin.z, 0.0],
                    };
                    (self.dev_fns.vkCmdPushConstants)(
                        cmd,
                        self.layout_push_ubo_2tex,
                        VK_SHADER_STAGE_VERTEX_BIT | VK_SHADER_STAGE_FRAGMENT_BIT,
                        0,
                        16,
                        &push as *const SectionPush as *const c_void,
                    );
                    (self.dev_fns.vkCmdDrawIndexed)(cmd, m.index_count, 1, 0, 0, 0);
                }
            }
            (self.dev_fns.vkCmdEndRenderPass)(cmd);
        }

        // 4. Copy updated scene_depth -> depth_copy for underwater PostPass absorption
        self.record_copy_depth_only(cmd);

        // 5. Transition hdr_color to SHADER_READ_ONLY_OPTIMAL for TaaPass
        self.record_hdr_to_shader_read(cmd);

        // 5b. TaaPass (HDR temporal anti-aliasing resolve -> taa_history[taa_write])
        let taa_write = self.taa_write_idx;
        let rp_taa = VkRenderPassBeginInfo {
            sType: VK_STRUCTURE_TYPE_RENDER_PASS_BEGIN_INFO,
            pNext: std::ptr::null(),
            renderPass: self.render_pass_taa,
            framebuffer: self.fbs_taa[taa_write],
            renderArea: scissor,
            clearValueCount: 0,
            pClearValues: std::ptr::null(),
        };
        unsafe {
            (self.dev_fns.vkCmdBeginRenderPass)(cmd, &rp_taa, VK_SUBPASS_CONTENTS_INLINE);
            (self.dev_fns.vkCmdBindPipeline)(cmd, VK_PIPELINE_BIND_POINT_GRAPHICS, self.pipe_taa);
            let sets = [self.ubo_sets[fi], self.taa_tex_sets[taa_write]];
            (self.dev_fns.vkCmdBindDescriptorSets)(
                cmd,
                VK_PIPELINE_BIND_POINT_GRAPHICS,
                self.layout_ubo_3tex,
                0,
                2,
                sets.as_ptr(),
                0,
                std::ptr::null(),
            );
            (self.dev_fns.vkCmdDraw)(cmd, 3, 1, 0, 0);
            (self.dev_fns.vkCmdEndRenderPass)(cmd);
        }

        // 6. PostPass -> Swapchain image
        let rp_post = VkRenderPassBeginInfo {
            sType: VK_STRUCTURE_TYPE_RENDER_PASS_BEGIN_INFO,
            pNext: std::ptr::null(),
            renderPass: self.render_pass_post,
            framebuffer: self.fbs_post[image_index as usize],
            renderArea: scissor,
            clearValueCount: 0,
            pClearValues: std::ptr::null(),
        };
        unsafe {
            (self.dev_fns.vkCmdBeginRenderPass)(cmd, &rp_post, VK_SUBPASS_CONTENTS_INLINE);
            (self.dev_fns.vkCmdBindPipeline)(cmd, VK_PIPELINE_BIND_POINT_GRAPHICS, self.pipe_post);
            let sets = [self.ubo_sets[fi], self.post_tex_sets[taa_write]];
            (self.dev_fns.vkCmdBindDescriptorSets)(
                cmd,
                VK_PIPELINE_BIND_POINT_GRAPHICS,
                self.layout_ubo_2tex,
                0,
                2,
                sets.as_ptr(),
                0,
                std::ptr::null(),
            );
            (self.dev_fns.vkCmdDraw)(cmd, 3, 1, 0, 0);

            // Built-in zero-dependency GUI overlay
            let ui_v_count = params.ui_verts.len().min(MAX_UI_VERTS);
            let ui_i_count = params.ui_indices.len().min(MAX_UI_INDICES);
            if ui_v_count > 0 && ui_i_count > 0 {
                let vbytes = slice_as_bytes(&params.ui_verts[..ui_v_count]);
                let ibytes = slice_as_bytes(&params.ui_indices[..ui_i_count]);
                std::ptr::copy_nonoverlapping(vbytes.as_ptr(), self.ui_vb_mapped[fi], vbytes.len());
                std::ptr::copy_nonoverlapping(ibytes.as_ptr(), self.ui_ib_mapped[fi], ibytes.len());

                (self.dev_fns.vkCmdBindPipeline)(cmd, VK_PIPELINE_BIND_POINT_GRAPHICS, self.pipe_ui);
                (self.dev_fns.vkCmdBindDescriptorSets)(
                    cmd,
                    VK_PIPELINE_BIND_POINT_GRAPHICS,
                    self.layout_ui,
                    0,
                    1,
                    &self.ui_tex_set,
                    0,
                    std::ptr::null(),
                );
                let zero_off = 0u64;
                (self.dev_fns.vkCmdBindVertexBuffers)(cmd, 0, 1, &self.ui_vb_buffers[fi], &zero_off);
                (self.dev_fns.vkCmdBindIndexBuffer)(cmd, self.ui_ib_buffers[fi], 0, VK_INDEX_TYPE_UINT32);
                let ui_push = SectionPush {
                    origin_and_flag: [
                        2.0 / self.swapchain_extent.width as f32,
                        2.0 / self.swapchain_extent.height as f32,
                        0.0,
                        0.0,
                    ],
                };
                (self.dev_fns.vkCmdPushConstants)(
                    cmd,
                    self.layout_ui,
                    VK_SHADER_STAGE_VERTEX_BIT | VK_SHADER_STAGE_FRAGMENT_BIT,
                    0,
                    16,
                    &ui_push as *const SectionPush as *const c_void,
                );
                let max_w = self.swapchain_extent.width as i32;
                let max_h = self.swapchain_extent.height as i32;
                if params.ui_batches.is_empty() {
                    let full_sc = VkRect2D {
                        offset: VkOffset2D { x: 0, y: 0 },
                        extent: self.swapchain_extent,
                    };
                    (self.dev_fns.vkCmdSetScissor)(cmd, 0, 1, &full_sc);
                    (self.dev_fns.vkCmdDrawIndexed)(cmd, ui_i_count as u32, 1, 0, 0, 0);
                } else {
                    for batch in params.ui_batches {
                        if batch.index_count == 0 {
                            continue;
                        }
                        let x0 = batch.clip[0].clamp(0, max_w);
                        let y0 = batch.clip[1].clamp(0, max_h);
                        let x1 = batch.clip[2].clamp(x0, max_w);
                        let y1 = batch.clip[3].clamp(y0, max_h);
                        let w = (x1 - x0) as u32;
                        let h = (y1 - y0) as u32;
                        if w == 0 || h == 0 {
                            continue;
                        }
                        let sc = VkRect2D {
                            offset: VkOffset2D { x: x0, y: y0 },
                            extent: VkExtent2D { width: w, height: h },
                        };
                        (self.dev_fns.vkCmdSetScissor)(cmd, 0, 1, &sc);
                        let avail = (ui_i_count as u32).saturating_sub(batch.index_offset);
                        let draw_cnt = batch.index_count.min(avail);
                        if draw_cnt > 0 {
                            (self.dev_fns.vkCmdDrawIndexed)(cmd, draw_cnt, 1, batch.index_offset, 0, 0);
                        }
                    }
                }
            }

            (self.dev_fns.vkCmdEndRenderPass)(cmd);
            (self.dev_fns.vkEndCommandBuffer)(cmd);
        }

        // Submit & Present
        let wait_stages = VK_PIPELINE_STAGE_COLOR_ATTACHMENT_OUTPUT_BIT;
        let render_done_sem = self.render_finished_semaphores[image_index as usize];
        let submit = VkSubmitInfo {
            sType: VK_STRUCTURE_TYPE_SUBMIT_INFO,
            pNext: std::ptr::null(),
            waitSemaphoreCount: 1,
            pWaitSemaphores: &self.image_available_semaphores[fi],
            pWaitDstStageMask: &wait_stages,
            commandBufferCount: 1,
            pCommandBuffers: &cmd,
            signalSemaphoreCount: 1,
            pSignalSemaphores: &render_done_sem,
        };
        let res = unsafe { (self.dev_fns.vkQueueSubmit)(self.graphics_queue, 1, &submit, fence) };
        if res != VK_SUCCESS {
            return Err(format!("vkQueueSubmit failed: {res}"));
        }

        let present = VkPresentInfoKHR {
            sType: VK_STRUCTURE_TYPE_PRESENT_INFO_KHR,
            pNext: std::ptr::null(),
            waitSemaphoreCount: 1,
            pWaitSemaphores: &render_done_sem,
            swapchainCount: 1,
            pSwapchains: &self.swapchain,
            pImageIndices: &image_index,
            pResults: std::ptr::null_mut(),
        };
        let pres_res = unsafe { (self.dev_fns.vkQueuePresentKHR)(self.graphics_queue, &present) };
        self.frame_index = (self.frame_index + 1) % MAX_FRAMES_IN_FLIGHT;
        self.taa_write_idx ^= 1;
        self.taa_reset_needed = false;

        if pres_res == VK_ERROR_OUT_OF_DATE_KHR || pres_res == VK_SUBOPTIMAL_KHR {
            return Ok(None);
        } else if pres_res != VK_SUCCESS {
            return Err(format!("vkQueuePresentKHR failed: {pres_res}"));
        }

        Ok(Some(FrameStats {
            visible_sections: self.scratch_opaque.len(),
            loaded_sections: self.sections.len(),
            gpu_slabs: self.buffer_pool.slab_count(),
            gpu_used_mb: self.buffer_pool.used_bytes() as f32 / (1024.0 * 1024.0),
            vram_capacity_mb: self.buffer_pool.total_bytes() as f32 / (1024.0 * 1024.0),
        }))
    }

    fn record_budgeted_uploads(
        &mut self,
        cmd: VkCommandBuffer,
        fi: usize,
        camera_pos: Vec3,
        budget_override: usize,
        pending: &mut Vec<PendingUpload>,
    ) -> Result<(), String> {
        if pending.is_empty() {
            return Ok(());
        }

        // Prioritize closest chunks to camera
        pending.sort_by(|a, b| {
            let ca = Vec3::new(a.key.0 as f32 * 16.0 + 8.0, a.key.1 as f32 * 16.0 + 8.0, a.key.2 as f32 * 16.0 + 8.0);
            let cb = Vec3::new(b.key.0 as f32 * 16.0 + 8.0, b.key.1 as f32 * 16.0 + 8.0, b.key.2 as f32 * 16.0 + 8.0);
            let da = (ca - camera_pos).length_sq();
            let db = (cb - camera_pos).length_sq();
            // Sort descending so pop() yields closest first!
            db.total_cmp(&da)
        });

        let base_budget = if budget_override > 0 {
            budget_override
        } else {
            MAX_UPLOADS_PER_FRAME
        };
        let max_count = if self.sections.len() < 64 {
            base_budget * 2
        } else {
            base_budget
        };
        let max_bytes = if self.sections.len() < 64 {
            MAX_UPLOAD_BYTES_PER_FRAME * 2
        } else {
            MAX_UPLOAD_BYTES_PER_FRAME
        };

        let mut uploaded_count = 0usize;
        let mut uploaded_bytes = 0u64;
        let mut copy_ops = std::mem::take(&mut self.scratch_copy_ops);
        copy_ops.clear();

        while let Some(item) = pending.last() {
            let need_bytes = (item.opaque_verts.len() * 12
                + item.opaque_indices.len() * 4
                + item.water_verts.len() * 8
                + item.water_indices.len() * 4) as u64;

            if uploaded_count > 0
                && (uploaded_count >= max_count || uploaded_bytes + need_bytes > max_bytes)
            {
                break;
            }
            if self.staging[fi].write_head + need_bytes + 128 > self.staging[fi].capacity {
                break;
            }

            let item = pending.pop().unwrap();
            if let Some(existing) = self.sections.get(&item.key) {
                if item.epoch < existing.epoch {
                    continue;
                }
            }

            let mut upload_part = |vbytes: &[u8], ibytes: &[u8], idx_cnt: u32| -> Result<Option<GpuMeshPart>, String> {
                if idx_cnt == 0 || vbytes.is_empty() || ibytes.is_empty() {
                    return Ok(None);
                }
                let src_v = self.staging[fi]
                    .push_bytes(vbytes)
                    .ok_or_else(|| "Staging ring exhausted".to_string())?;
                let src_i = self.staging[fi]
                    .push_bytes(ibytes)
                    .ok_or_else(|| "Staging ring exhausted".to_string())?;

                let vbuf = self.buffer_pool.alloc(&self.dev_fns, self.device, vbytes.len() as u64)?;
                let ibuf = self.buffer_pool.alloc(&self.dev_fns, self.device, ibytes.len() as u64)?;

                copy_ops.push((
                    vbuf.buffer,
                    VkBufferCopy {
                        srcOffset: src_v,
                        dstOffset: vbuf.offset,
                        size: vbytes.len() as u64,
                    },
                ));
                copy_ops.push((
                    ibuf.buffer,
                    VkBufferCopy {
                        srcOffset: src_i,
                        dstOffset: ibuf.offset,
                        size: ibytes.len() as u64,
                    },
                ));
                Ok(Some(GpuMeshPart {
                    vbuf,
                    ibuf,
                    index_count: idx_cnt,
                }))
            };

            let op_part = upload_part(
                slice_as_bytes(&item.opaque_verts),
                slice_as_bytes(&item.opaque_indices),
                item.opaque_indices.len() as u32,
            )?;
            let wt_part = upload_part(
                slice_as_bytes(&item.water_verts),
                slice_as_bytes(&item.water_indices),
                item.water_indices.len() as u32,
            )?;

            if let Some(old) = self.sections.remove(&item.key) {
                if let Some(m) = old.opaque {
                    self.buffer_pool.defer_free(fi, m.vbuf);
                    self.buffer_pool.defer_free(fi, m.ibuf);
                }
                if let Some(m) = old.water {
                    self.buffer_pool.defer_free(fi, m.vbuf);
                    self.buffer_pool.defer_free(fi, m.ibuf);
                }
            }

            if op_part.is_some() || wt_part.is_some() {
                let origin = Vec3::new(
                    item.key.0 as f32 * 16.0,
                    item.key.1 as f32 * 16.0,
                    item.key.2 as f32 * 16.0,
                );
                self.sections.insert(
                    item.key,
                    GpuSection {
                        opaque: op_part,
                        water: wt_part,
                        epoch: item.epoch,
                        min: origin - Vec3::splat(0.25),
                        max: origin + Vec3::splat(16.25),
                        origin,
                    },
                );
            }

            uploaded_count += 1;
            uploaded_bytes += need_bytes;
        }

        if !copy_ops.is_empty() {
            let stg_buf = self.staging[fi].buffer;
            for (dst_buf, region) in &copy_ops {
                unsafe {
                    (self.dev_fns.vkCmdCopyBuffer)(cmd, stg_buf, *dst_buf, 1, region);
                }
            }
            let barrier = VkBufferMemoryBarrier {
                sType: VK_STRUCTURE_TYPE_BUFFER_MEMORY_BARRIER,
                pNext: std::ptr::null(),
                srcAccessMask: VK_ACCESS_TRANSFER_WRITE_BIT,
                dstAccessMask: VK_ACCESS_VERTEX_ATTRIBUTE_READ_BIT | VK_ACCESS_INDEX_READ_BIT,
                srcQueueFamilyIndex: VK_QUEUE_FAMILY_IGNORED,
                dstQueueFamilyIndex: VK_QUEUE_FAMILY_IGNORED,
                buffer: 0,
                offset: 0,
                size: VK_WHOLE_SIZE,
            };
            let _ = barrier;
            // Use global memory barrier for all arena buffers at once
            #[repr(C)]
            struct VkMemoryBarrierLocal {
                s_type: u32,
                p_next: *const c_void,
                src_access: VkFlags,
                dst_access: VkFlags,
            }
            let mem_barrier = VkMemoryBarrierLocal {
                s_type: VK_STRUCTURE_TYPE_MEMORY_BARRIER,
                p_next: std::ptr::null(),
                src_access: VK_ACCESS_TRANSFER_WRITE_BIT,
                dst_access: VK_ACCESS_VERTEX_ATTRIBUTE_READ_BIT | VK_ACCESS_INDEX_READ_BIT,
            };
            unsafe {
                (self.dev_fns.vkCmdPipelineBarrier)(
                    cmd,
                    VK_PIPELINE_STAGE_TRANSFER_BIT,
                    VK_PIPELINE_STAGE_VERTEX_INPUT_BIT,
                    0,
                    1,
                    &mem_barrier as *const VkMemoryBarrierLocal as *const c_void,
                    0,
                    std::ptr::null(),
                    0,
                    std::ptr::null(),
                );
            }
        }
        self.scratch_copy_ops = copy_ops;
        Ok(())
    }

    fn record_copy_color_and_depth(&self, cmd: VkCommandBuffer) {
        let pre = [
            img_barrier(
                self.hdr_color.image,
                VK_IMAGE_ASPECT_COLOR_BIT,
                VK_ACCESS_COLOR_ATTACHMENT_WRITE_BIT,
                VK_ACCESS_TRANSFER_READ_BIT,
                VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL,
                VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL,
            ),
            img_barrier(
                self.scene_color_copy.image,
                VK_IMAGE_ASPECT_COLOR_BIT,
                0,
                VK_ACCESS_TRANSFER_WRITE_BIT,
                VK_IMAGE_LAYOUT_UNDEFINED,
                VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL,
            ),
            img_barrier(
                self.scene_depth.image,
                VK_IMAGE_ASPECT_DEPTH_BIT,
                VK_ACCESS_DEPTH_STENCIL_ATTACHMENT_WRITE_BIT,
                VK_ACCESS_TRANSFER_READ_BIT,
                VK_IMAGE_LAYOUT_DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
                VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL,
            ),
            img_barrier(
                self.depth_copy.image,
                VK_IMAGE_ASPECT_DEPTH_BIT,
                0,
                VK_ACCESS_TRANSFER_WRITE_BIT,
                VK_IMAGE_LAYOUT_UNDEFINED,
                VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL,
            ),
        ];
        unsafe {
            (self.dev_fns.vkCmdPipelineBarrier)(
                cmd,
                VK_PIPELINE_STAGE_COLOR_ATTACHMENT_OUTPUT_BIT | VK_PIPELINE_STAGE_LATE_FRAGMENT_TESTS_BIT,
                VK_PIPELINE_STAGE_TRANSFER_BIT,
                0,
                0,
                std::ptr::null(),
                0,
                std::ptr::null(),
                pre.len() as u32,
                pre.as_ptr(),
            );
        }

        let extent3 = VkExtent3D {
            width: self.swapchain_extent.width,
            height: self.swapchain_extent.height,
            depth: 1,
        };
        let color_region = VkImageCopy {
            srcSubresource: VkImageSubresourceLayers {
                aspectMask: VK_IMAGE_ASPECT_COLOR_BIT,
                mipLevel: 0,
                baseArrayLayer: 0,
                layerCount: 1,
            },
            srcOffset: VkOffset3D::default(),
            dstSubresource: VkImageSubresourceLayers {
                aspectMask: VK_IMAGE_ASPECT_COLOR_BIT,
                mipLevel: 0,
                baseArrayLayer: 0,
                layerCount: 1,
            },
            dstOffset: VkOffset3D::default(),
            extent: extent3,
        };
        let depth_region = VkImageCopy {
            srcSubresource: VkImageSubresourceLayers {
                aspectMask: VK_IMAGE_ASPECT_DEPTH_BIT,
                mipLevel: 0,
                baseArrayLayer: 0,
                layerCount: 1,
            },
            srcOffset: VkOffset3D::default(),
            dstSubresource: VkImageSubresourceLayers {
                aspectMask: VK_IMAGE_ASPECT_DEPTH_BIT,
                mipLevel: 0,
                baseArrayLayer: 0,
                layerCount: 1,
            },
            dstOffset: VkOffset3D::default(),
            extent: extent3,
        };
        unsafe {
            (self.dev_fns.vkCmdCopyImage)(
                cmd,
                self.hdr_color.image,
                VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL,
                self.scene_color_copy.image,
                VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL,
                1,
                &color_region,
            );
            (self.dev_fns.vkCmdCopyImage)(
                cmd,
                self.scene_depth.image,
                VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL,
                self.depth_copy.image,
                VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL,
                1,
                &depth_region,
            );
        }

        let post = [
            img_barrier(
                self.hdr_color.image,
                VK_IMAGE_ASPECT_COLOR_BIT,
                VK_ACCESS_TRANSFER_READ_BIT,
                VK_ACCESS_COLOR_ATTACHMENT_READ_BIT | VK_ACCESS_COLOR_ATTACHMENT_WRITE_BIT,
                VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL,
                VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL,
            ),
            img_barrier(
                self.scene_color_copy.image,
                VK_IMAGE_ASPECT_COLOR_BIT,
                VK_ACCESS_TRANSFER_WRITE_BIT,
                VK_ACCESS_SHADER_READ_BIT,
                VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL,
                VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL,
            ),
            img_barrier(
                self.scene_depth.image,
                VK_IMAGE_ASPECT_DEPTH_BIT,
                VK_ACCESS_TRANSFER_READ_BIT,
                VK_ACCESS_DEPTH_STENCIL_ATTACHMENT_READ_BIT
                    | VK_ACCESS_DEPTH_STENCIL_ATTACHMENT_WRITE_BIT,
                VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL,
                VK_IMAGE_LAYOUT_DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
            ),
            img_barrier(
                self.depth_copy.image,
                VK_IMAGE_ASPECT_DEPTH_BIT,
                VK_ACCESS_TRANSFER_WRITE_BIT,
                VK_ACCESS_SHADER_READ_BIT,
                VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL,
                VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL,
            ),
        ];
        unsafe {
            (self.dev_fns.vkCmdPipelineBarrier)(
                cmd,
                VK_PIPELINE_STAGE_TRANSFER_BIT,
                VK_PIPELINE_STAGE_COLOR_ATTACHMENT_OUTPUT_BIT
                    | VK_PIPELINE_STAGE_EARLY_FRAGMENT_TESTS_BIT
                    | VK_PIPELINE_STAGE_FRAGMENT_SHADER_BIT,
                0,
                0,
                std::ptr::null(),
                0,
                std::ptr::null(),
                post.len() as u32,
                post.as_ptr(),
            );
        }
    }

    fn record_copy_depth_only(&self, cmd: VkCommandBuffer) {
        let pre = [
            img_barrier(
                self.scene_depth.image,
                VK_IMAGE_ASPECT_DEPTH_BIT,
                VK_ACCESS_DEPTH_STENCIL_ATTACHMENT_WRITE_BIT,
                VK_ACCESS_TRANSFER_READ_BIT,
                VK_IMAGE_LAYOUT_DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
                VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL,
            ),
            img_barrier(
                self.depth_copy.image,
                VK_IMAGE_ASPECT_DEPTH_BIT,
                VK_ACCESS_SHADER_READ_BIT,
                VK_ACCESS_TRANSFER_WRITE_BIT,
                VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL,
                VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL,
            ),
        ];
        unsafe {
            (self.dev_fns.vkCmdPipelineBarrier)(
                cmd,
                VK_PIPELINE_STAGE_LATE_FRAGMENT_TESTS_BIT | VK_PIPELINE_STAGE_FRAGMENT_SHADER_BIT,
                VK_PIPELINE_STAGE_TRANSFER_BIT,
                0,
                0,
                std::ptr::null(),
                0,
                std::ptr::null(),
                pre.len() as u32,
                pre.as_ptr(),
            );
        }

        let region = VkImageCopy {
            srcSubresource: VkImageSubresourceLayers {
                aspectMask: VK_IMAGE_ASPECT_DEPTH_BIT,
                mipLevel: 0,
                baseArrayLayer: 0,
                layerCount: 1,
            },
            srcOffset: VkOffset3D::default(),
            dstSubresource: VkImageSubresourceLayers {
                aspectMask: VK_IMAGE_ASPECT_DEPTH_BIT,
                mipLevel: 0,
                baseArrayLayer: 0,
                layerCount: 1,
            },
            dstOffset: VkOffset3D::default(),
            extent: VkExtent3D {
                width: self.swapchain_extent.width,
                height: self.swapchain_extent.height,
                depth: 1,
            },
        };
        unsafe {
            (self.dev_fns.vkCmdCopyImage)(
                cmd,
                self.scene_depth.image,
                VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL,
                self.depth_copy.image,
                VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL,
                1,
                &region,
            );
        }

        let post = [
            img_barrier(
                self.scene_depth.image,
                VK_IMAGE_ASPECT_DEPTH_BIT,
                VK_ACCESS_TRANSFER_READ_BIT,
                VK_ACCESS_DEPTH_STENCIL_ATTACHMENT_READ_BIT,
                VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL,
                VK_IMAGE_LAYOUT_DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
            ),
            img_barrier(
                self.depth_copy.image,
                VK_IMAGE_ASPECT_DEPTH_BIT,
                VK_ACCESS_TRANSFER_WRITE_BIT,
                VK_ACCESS_SHADER_READ_BIT,
                VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL,
                VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL,
            ),
        ];
        unsafe {
            (self.dev_fns.vkCmdPipelineBarrier)(
                cmd,
                VK_PIPELINE_STAGE_TRANSFER_BIT,
                VK_PIPELINE_STAGE_EARLY_FRAGMENT_TESTS_BIT | VK_PIPELINE_STAGE_FRAGMENT_SHADER_BIT,
                0,
                0,
                std::ptr::null(),
                0,
                std::ptr::null(),
                post.len() as u32,
                post.as_ptr(),
            );
        }
    }

    fn record_hdr_to_shader_read(&self, cmd: VkCommandBuffer) {
        let b = img_barrier(
            self.hdr_color.image,
            VK_IMAGE_ASPECT_COLOR_BIT,
            VK_ACCESS_COLOR_ATTACHMENT_WRITE_BIT,
            VK_ACCESS_SHADER_READ_BIT,
            VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL,
            VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL,
        );
        unsafe {
            (self.dev_fns.vkCmdPipelineBarrier)(
                cmd,
                VK_PIPELINE_STAGE_COLOR_ATTACHMENT_OUTPUT_BIT,
                VK_PIPELINE_STAGE_FRAGMENT_SHADER_BIT,
                0,
                0,
                std::ptr::null(),
                0,
                std::ptr::null(),
                1,
                &b,
            );
        }
    }

    fn create_pipelines(&mut self) -> Result<(), String> {
        let sky_v = create_shader_module(&self.dev_fns, self.device, include_bytes!(concat!(env!("OUT_DIR"), "/sky.vert.spv")))?;
        let sky_f = create_shader_module(&self.dev_fns, self.device, include_bytes!(concat!(env!("OUT_DIR"), "/sky.frag.spv")))?;
        let ter_v = create_shader_module(&self.dev_fns, self.device, include_bytes!(concat!(env!("OUT_DIR"), "/terrain.vert.spv")))?;
        let ter_f = create_shader_module(&self.dev_fns, self.device, include_bytes!(concat!(env!("OUT_DIR"), "/terrain.frag.spv")))?;
        let sel_v = create_shader_module(&self.dev_fns, self.device, include_bytes!(concat!(env!("OUT_DIR"), "/selection.vert.spv")))?;
        let sel_f = create_shader_module(&self.dev_fns, self.device, include_bytes!(concat!(env!("OUT_DIR"), "/selection.frag.spv")))?;
        let wat_v = create_shader_module(&self.dev_fns, self.device, include_bytes!(concat!(env!("OUT_DIR"), "/water.vert.spv")))?;
        let wat_f = create_shader_module(&self.dev_fns, self.device, include_bytes!(concat!(env!("OUT_DIR"), "/water.frag.spv")))?;
        let cld_v = create_shader_module(&self.dev_fns, self.device, include_bytes!(concat!(env!("OUT_DIR"), "/clouds.vert.spv")))?;
        let cld_f = create_shader_module(&self.dev_fns, self.device, include_bytes!(concat!(env!("OUT_DIR"), "/clouds.frag.spv")))?;
        let pst_v = create_shader_module(&self.dev_fns, self.device, include_bytes!(concat!(env!("OUT_DIR"), "/post.vert.spv")))?;
        let taa_f = create_shader_module(&self.dev_fns, self.device, include_bytes!(concat!(env!("OUT_DIR"), "/taa.frag.spv")))?;
        let pst_f = create_shader_module(&self.dev_fns, self.device, include_bytes!(concat!(env!("OUT_DIR"), "/post.frag.spv")))?;
        let ui_v = create_shader_module(&self.dev_fns, self.device, include_bytes!(concat!(env!("OUT_DIR"), "/ui.vert.spv")))?;
        let ui_f = create_shader_module(&self.dev_fns, self.device, include_bytes!(concat!(env!("OUT_DIR"), "/ui.frag.spv")))?;

        self.pipe_sky = build_graphics_pipeline(
            &self.dev_fns,
            self.device,
            self.render_pass_opaque,
            self.layout_ubo_only,
            sky_v,
            sky_f,
            PipelineOpts {
                stride: 0,
                attr_format: 0,
                is_ui: false,
                is_char: false,
                topology: VK_PRIMITIVE_TOPOLOGY_TRIANGLE_LIST,
                cull_mode: VK_CULL_MODE_NONE,
                front_face: VK_FRONT_FACE_CLOCKWISE,
                depth_test: false,
                depth_write: false,
                depth_op: VK_COMPARE_OP_ALWAYS,
                blend: false,
            },
        )?;

        self.pipe_terrain = build_graphics_pipeline(
            &self.dev_fns,
            self.device,
            self.render_pass_opaque,
            self.layout_push_ubo_1tex,
            ter_v,
            ter_f,
            PipelineOpts {
                stride: 12,
                attr_format: VK_FORMAT_R32G32B32_UINT,
                is_ui: false,
                is_char: false,
                topology: VK_PRIMITIVE_TOPOLOGY_TRIANGLE_LIST,
                cull_mode: VK_CULL_MODE_BACK_BIT,
                front_face: VK_FRONT_FACE_COUNTER_CLOCKWISE,
                depth_test: true,
                depth_write: true,
                depth_op: VK_COMPARE_OP_GREATER_OR_EQUAL,
                blend: false,
            },
        )?;

        self.pipe_selection = build_graphics_pipeline(
            &self.dev_fns,
            self.device,
            self.render_pass_opaque,
            self.layout_push_ubo,
            sel_v,
            sel_f,
            PipelineOpts {
                stride: 12,
                attr_format: VK_FORMAT_R32G32B32_SFLOAT,
                is_ui: false,
                is_char: false,
                topology: VK_PRIMITIVE_TOPOLOGY_LINE_LIST,
                cull_mode: VK_CULL_MODE_NONE,
                front_face: VK_FRONT_FACE_CLOCKWISE,
                depth_test: true,
                depth_write: false,
                depth_op: VK_COMPARE_OP_GREATER_OR_EQUAL,
                blend: true,
            },
        )?;

        self.pipe_water = build_graphics_pipeline(
            &self.dev_fns,
            self.device,
            self.render_pass_water,
            self.layout_push_ubo_2tex,
            wat_v,
            wat_f,
            PipelineOpts {
                stride: 8,
                attr_format: VK_FORMAT_R32G32_UINT,
                is_ui: false,
                is_char: false,
                topology: VK_PRIMITIVE_TOPOLOGY_TRIANGLE_LIST,
                cull_mode: VK_CULL_MODE_NONE,
                front_face: VK_FRONT_FACE_COUNTER_CLOCKWISE,
                depth_test: true,
                depth_write: true,
                depth_op: VK_COMPARE_OP_GREATER_OR_EQUAL,
                blend: false,
            },
        )?;

        self.pipe_clouds = build_graphics_pipeline(
            &self.dev_fns,
            self.device,
            self.render_pass_opaque,
            self.layout_push_ubo,
            cld_v,
            cld_f,
            PipelineOpts {
                stride: 8,
                attr_format: VK_FORMAT_R32G32_UINT,
                is_ui: false,
                is_char: false,
                topology: VK_PRIMITIVE_TOPOLOGY_TRIANGLE_LIST,
                cull_mode: VK_CULL_MODE_BACK_BIT,
                front_face: VK_FRONT_FACE_COUNTER_CLOCKWISE,
                depth_test: true,
                depth_write: true,
                depth_op: VK_COMPARE_OP_GREATER_OR_EQUAL,
                blend: false,
            },
        )?;

        let chr_v = create_shader_module(
            &self.dev_fns,
            self.device,
            include_bytes!(concat!(env!("OUT_DIR"), "/char.vert.spv")),
        )?;
        let chr_f = create_shader_module(
            &self.dev_fns,
            self.device,
            include_bytes!(concat!(env!("OUT_DIR"), "/char.frag.spv")),
        )?;
        self.pipe_character = build_graphics_pipeline(
            &self.dev_fns,
            self.device,
            self.render_pass_opaque,
            self.layout_ubo_only,
            chr_v,
            chr_f,
            PipelineOpts {
                stride: std::mem::size_of::<CharVertex>() as u32,
                attr_format: 0,
                is_ui: false,
                is_char: true,
                topology: VK_PRIMITIVE_TOPOLOGY_TRIANGLE_LIST,
                cull_mode: VK_CULL_MODE_BACK_BIT,
                front_face: VK_FRONT_FACE_COUNTER_CLOCKWISE,
                depth_test: true,
                depth_write: true,
                depth_op: VK_COMPARE_OP_GREATER_OR_EQUAL,
                blend: false,
            },
        )?;
        unsafe {
            (self.dev_fns.vkDestroyShaderModule)(self.device, chr_v, std::ptr::null());
            (self.dev_fns.vkDestroyShaderModule)(self.device, chr_f, std::ptr::null());
        }

        self.pipe_taa = build_graphics_pipeline(
            &self.dev_fns,
            self.device,
            self.render_pass_taa,
            self.layout_ubo_3tex,
            pst_v,
            taa_f,
            PipelineOpts {
                stride: 0,
                attr_format: 0,
                is_ui: false,
                is_char: false,
                topology: VK_PRIMITIVE_TOPOLOGY_TRIANGLE_LIST,
                cull_mode: VK_CULL_MODE_NONE,
                front_face: VK_FRONT_FACE_CLOCKWISE,
                depth_test: false,
                depth_write: false,
                depth_op: VK_COMPARE_OP_ALWAYS,
                blend: false,
            },
        )?;

        self.pipe_post = build_graphics_pipeline(
            &self.dev_fns,
            self.device,
            self.render_pass_post,
            self.layout_ubo_2tex,
            pst_v,
            pst_f,
            PipelineOpts {
                stride: 0,
                attr_format: 0,
                is_ui: false,
                is_char: false,
                topology: VK_PRIMITIVE_TOPOLOGY_TRIANGLE_LIST,
                cull_mode: VK_CULL_MODE_NONE,
                front_face: VK_FRONT_FACE_CLOCKWISE,
                depth_test: false,
                depth_write: false,
                depth_op: VK_COMPARE_OP_ALWAYS,
                blend: false,
            },
        )?;

        self.pipe_ui = build_graphics_pipeline(
            &self.dev_fns,
            self.device,
            self.render_pass_post,
            self.layout_ui,
            ui_v,
            ui_f,
            PipelineOpts {
                stride: std::mem::size_of::<UiVertex>() as u32,
                attr_format: 0,
                is_ui: true,
                is_char: false,
                topology: VK_PRIMITIVE_TOPOLOGY_TRIANGLE_LIST,
                cull_mode: VK_CULL_MODE_NONE,
                front_face: VK_FRONT_FACE_CLOCKWISE,
                depth_test: false,
                depth_write: false,
                depth_op: VK_COMPARE_OP_ALWAYS,
                blend: true,
            },
        )?;

        for m in [
            sky_v, sky_f, ter_v, ter_f, sel_v, sel_f, wat_v, wat_f, cld_v, cld_f, pst_v, taa_f, pst_f, ui_v, ui_f,
        ] {
            unsafe { (self.dev_fns.vkDestroyShaderModule)(self.device, m, std::ptr::null()) };
        }
        Ok(())
    }

    fn destroy_swapchain_dependent(&mut self) {
        let d = &self.dev_fns;
        unsafe {
            for p in [
                &mut self.pipe_sky,
                &mut self.pipe_terrain,
                &mut self.pipe_character,
                &mut self.pipe_selection,
                &mut self.pipe_water,
                &mut self.pipe_clouds,
                &mut self.pipe_taa,
                &mut self.pipe_post,
                &mut self.pipe_ui,
            ] {
                if *p != 0 {
                    (d.vkDestroyPipeline)(self.device, *p, std::ptr::null());
                    *p = 0;
                }
            }
            for fb in &mut self.fbs_taa {
                if *fb != 0 {
                    (d.vkDestroyFramebuffer)(self.device, *fb, std::ptr::null());
                    *fb = 0;
                }
            }
            for fb in self.fbs_post.drain(..) {
                (d.vkDestroyFramebuffer)(self.device, fb, std::ptr::null());
            }
            if self.fb_opaque != 0 {
                (d.vkDestroyFramebuffer)(self.device, self.fb_opaque, std::ptr::null());
                self.fb_opaque = 0;
            }
            for rp in [
                &mut self.render_pass_opaque,
                &mut self.render_pass_water,
                &mut self.render_pass_taa,
                &mut self.render_pass_post,
            ] {
                if *rp != 0 {
                    (d.vkDestroyRenderPass)(self.device, *rp, std::ptr::null());
                    *rp = 0;
                }
            }
            self.hdr_color.destroy(d, self.device);
            self.scene_color_copy.destroy(d, self.device);
            self.scene_depth.destroy(d, self.device);
            self.depth_copy.destroy(d, self.device);
            self.taa_history[0].destroy(d, self.device);
            self.taa_history[1].destroy(d, self.device);
            for sem in self.render_finished_semaphores.drain(..) {
                (d.vkDestroySemaphore)(self.device, sem, std::ptr::null());
            }
            for view in self.swapchain_views.drain(..) {
                (d.vkDestroyImageView)(self.device, view, std::ptr::null());
            }
            self.swapchain_images.clear();
            if self.swapchain != 0 {
                (d.vkDestroySwapchainKHR)(self.device, self.swapchain, std::ptr::null());
                self.swapchain = 0;
            }
        }
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        unsafe {
            (self.dev_fns.vkDeviceWaitIdle)(self.device);
            self.destroy_swapchain_dependent();
            self.ui_atlas.destroy(&self.dev_fns, self.device);
            self.msdf_atlas.destroy(&self.dev_fns, self.device);
            self.block_atlas.destroy(&self.dev_fns, self.device);
            self.buffer_pool.destroy(&self.dev_fns, self.device);
            for s in &mut self.staging {
                s.destroy(&self.dev_fns, self.device);
            }
            for i in 0..MAX_FRAMES_IN_FLIGHT {
                for (mapped, buf, mem) in [
                    (self.ubo_mapped[i], self.ubo_buffers[i], self.ubo_memories[i]),
                    (self.ui_vb_mapped[i], self.ui_vb_buffers[i], self.ui_vb_memories[i]),
                    (self.ui_ib_mapped[i], self.ui_ib_buffers[i], self.ui_ib_memories[i]),
                    (self.char_vb_mapped[i], self.char_vb_buffers[i], self.char_vb_memories[i]),
                    (self.char_ib_mapped[i], self.char_ib_buffers[i], self.char_ib_memories[i]),
                ] {
                    if !mapped.is_null() {
                        (self.dev_fns.vkUnmapMemory)(self.device, mem);
                    }
                    if buf != 0 {
                        (self.dev_fns.vkDestroyBuffer)(self.device, buf, std::ptr::null());
                    }
                    if mem != 0 {
                        (self.dev_fns.vkFreeMemory)(self.device, mem, std::ptr::null());
                    }
                }
                if self.image_available_semaphores[i] != 0 {
                    (self.dev_fns.vkDestroySemaphore)(
                        self.device,
                        self.image_available_semaphores[i],
                        std::ptr::null(),
                    );
                }
                if self.in_flight_fences[i] != 0 {
                    (self.dev_fns.vkDestroyFence)(self.device, self.in_flight_fences[i], std::ptr::null());
                }
            }
            for l in [
                self.layout_ubo_only,
                self.layout_push_ubo,
                self.layout_push_ubo_1tex,
                self.layout_ubo_2tex,
                self.layout_push_ubo_2tex,
                self.layout_ubo_3tex,
                self.layout_ui,
            ] {
                if l != 0 {
                    (self.dev_fns.vkDestroyPipelineLayout)(self.device, l, std::ptr::null());
                }
            }
            if self.desc_pool != 0 {
                (self.dev_fns.vkDestroyDescriptorPool)(self.device, self.desc_pool, std::ptr::null());
            }
            for dl in [
                self.desc_set_layout_ubo,
                self.desc_set_layout_2tex,
                self.desc_set_layout_1tex,
                self.desc_set_layout_3tex,
            ] {
                if dl != 0 {
                    (self.dev_fns.vkDestroyDescriptorSetLayout)(self.device, dl, std::ptr::null());
                }
            }
            if self.linear_sampler != 0 {
                (self.dev_fns.vkDestroySampler)(self.device, self.linear_sampler, std::ptr::null());
            }
            if self.nearest_sampler != 0 {
                (self.dev_fns.vkDestroySampler)(self.device, self.nearest_sampler, std::ptr::null());
            }
            if self.block_sampler != 0 {
                (self.dev_fns.vkDestroySampler)(self.device, self.block_sampler, std::ptr::null());
            }
            if self.command_pool != 0 {
                (self.dev_fns.vkDestroyCommandPool)(self.device, self.command_pool, std::ptr::null());
            }
            if self.device != std::ptr::null_mut() {
                (self.dev_fns.vkDestroyDevice)(self.device, std::ptr::null());
            }
            if self.surface != 0 {
                (self.inst_fns.vkDestroySurfaceKHR)(self.instance, self.surface, std::ptr::null());
            }
            if self.instance != std::ptr::null_mut() {
                (self.inst_fns.vkDestroyInstance)(self.instance, std::ptr::null());
            }
        }
    }
}

struct PipelineOpts {
    stride: u32,
    attr_format: i32,
    is_ui: bool,
    is_char: bool,
    topology: i32,
    cull_mode: VkFlags,
    front_face: i32,
    depth_test: bool,
    depth_write: bool,
    depth_op: i32,
    blend: bool,
}

fn build_graphics_pipeline(
    dev: &VkDeviceFns,
    device: VkDevice,
    render_pass: VkRenderPass,
    layout: VkPipelineLayout,
    vert: VkShaderModule,
    frag: VkShaderModule,
    opts: PipelineOpts,
) -> Result<VkPipeline, String> {
    let entry_name = b"main\0".as_ptr() as *const c_char;
    let stages = [
        VkPipelineShaderStageCreateInfo {
            sType: VK_STRUCTURE_TYPE_PIPELINE_SHADER_STAGE_CREATE_INFO,
            pNext: std::ptr::null(),
            flags: 0,
            stage: VK_SHADER_STAGE_VERTEX_BIT,
            module: vert,
            pName: entry_name,
            pSpecializationInfo: std::ptr::null(),
        },
        VkPipelineShaderStageCreateInfo {
            sType: VK_STRUCTURE_TYPE_PIPELINE_SHADER_STAGE_CREATE_INFO,
            pNext: std::ptr::null(),
            flags: 0,
            stage: VK_SHADER_STAGE_FRAGMENT_BIT,
            module: frag,
            pName: entry_name,
            pSpecializationInfo: std::ptr::null(),
        },
    ];

    let binding = VkVertexInputBindingDescription {
        binding: 0,
        stride: opts.stride,
        inputRate: VK_VERTEX_INPUT_RATE_VERTEX,
    };
    let single_attr = [VkVertexInputAttributeDescription {
        location: 0,
        binding: 0,
        format: opts.attr_format,
        offset: 0,
    }];
    let ui_attrs = [
        VkVertexInputAttributeDescription {
            location: 0,
            binding: 0,
            format: VK_FORMAT_R32G32_SFLOAT,
            offset: 0,
        },
        VkVertexInputAttributeDescription {
            location: 1,
            binding: 0,
            format: VK_FORMAT_R32G32_SFLOAT,
            offset: 8,
        },
        VkVertexInputAttributeDescription {
            location: 2,
            binding: 0,
            format: VK_FORMAT_R8G8B8A8_UNORM,
            offset: 16,
        },
    ];
    let char_attrs = [
        VkVertexInputAttributeDescription {
            location: 0,
            binding: 0,
            format: VK_FORMAT_R32G32B32_SFLOAT,
            offset: 0,
        },
        VkVertexInputAttributeDescription {
            location: 1,
            binding: 0,
            format: VK_FORMAT_R32G32B32_SFLOAT,
            offset: 12,
        },
        VkVertexInputAttributeDescription {
            location: 2,
            binding: 0,
            format: VK_FORMAT_R32G32B32_SFLOAT,
            offset: 24,
        },
        VkVertexInputAttributeDescription {
            location: 3,
            binding: 0,
            format: VK_FORMAT_R32G32B32_SFLOAT,
            offset: 36,
        },
    ];
    let (attr_count, attr_ptr) = if opts.stride == 0 {
        (0u32, std::ptr::null())
    } else if opts.is_ui {
        (ui_attrs.len() as u32, ui_attrs.as_ptr())
    } else if opts.is_char {
        (char_attrs.len() as u32, char_attrs.as_ptr())
    } else {
        (1u32, single_attr.as_ptr())
    };
    let vertex_input = VkPipelineVertexInputStateCreateInfo {
        sType: VK_STRUCTURE_TYPE_PIPELINE_VERTEX_INPUT_STATE_CREATE_INFO,
        pNext: std::ptr::null(),
        flags: 0,
        vertexBindingDescriptionCount: if opts.stride > 0 { 1 } else { 0 },
        pVertexBindingDescriptions: if opts.stride > 0 { &binding } else { std::ptr::null() },
        vertexAttributeDescriptionCount: attr_count,
        pVertexAttributeDescriptions: attr_ptr,
    };

    let input_assembly = VkPipelineInputAssemblyStateCreateInfo {
        sType: VK_STRUCTURE_TYPE_PIPELINE_INPUT_ASSEMBLY_STATE_CREATE_INFO,
        pNext: std::ptr::null(),
        flags: 0,
        topology: opts.topology,
        primitiveRestartEnable: VK_FALSE,
    };

    let viewport_state = VkPipelineViewportStateCreateInfo {
        sType: VK_STRUCTURE_TYPE_PIPELINE_VIEWPORT_STATE_CREATE_INFO,
        pNext: std::ptr::null(),
        flags: 0,
        viewportCount: 1,
        pViewports: std::ptr::null(),
        scissorCount: 1,
        pScissors: std::ptr::null(),
    };

    let raster = VkPipelineRasterizationStateCreateInfo {
        sType: VK_STRUCTURE_TYPE_PIPELINE_RASTERIZATION_STATE_CREATE_INFO,
        pNext: std::ptr::null(),
        flags: 0,
        depthClampEnable: VK_FALSE,
        rasterizerDiscardEnable: VK_FALSE,
        polygonMode: VK_POLYGON_MODE_FILL,
        cullMode: opts.cull_mode,
        frontFace: opts.front_face,
        depthBiasEnable: VK_FALSE,
        depthBiasConstantFactor: 0.0,
        depthBiasClamp: 0.0,
        depthBiasSlopeFactor: 0.0,
        lineWidth: 1.0,
    };

    let multisample = VkPipelineMultisampleStateCreateInfo {
        sType: VK_STRUCTURE_TYPE_PIPELINE_MULTISAMPLE_STATE_CREATE_INFO,
        pNext: std::ptr::null(),
        flags: 0,
        rasterizationSamples: VK_SAMPLE_COUNT_1_BIT,
        sampleShadingEnable: VK_FALSE,
        minSampleShading: 1.0,
        pSampleMask: std::ptr::null(),
        alphaToCoverageEnable: VK_FALSE,
        alphaToOneEnable: VK_FALSE,
    };

    let depth_stencil = VkPipelineDepthStencilStateCreateInfo {
        sType: VK_STRUCTURE_TYPE_PIPELINE_DEPTH_STENCIL_STATE_CREATE_INFO,
        pNext: std::ptr::null(),
        flags: 0,
        depthTestEnable: if opts.depth_test { VK_TRUE } else { VK_FALSE },
        depthWriteEnable: if opts.depth_write { VK_TRUE } else { VK_FALSE },
        depthCompareOp: opts.depth_op,
        depthBoundsTestEnable: VK_FALSE,
        stencilTestEnable: VK_FALSE,
        front: VkStencilOpState::default(),
        back: VkStencilOpState::default(),
        minDepthBounds: 0.0,
        maxDepthBounds: 1.0,
    };

    let blend_att = VkPipelineColorBlendAttachmentState {
        blendEnable: if opts.blend { VK_TRUE } else { VK_FALSE },
        srcColorBlendFactor: VK_BLEND_FACTOR_SRC_ALPHA,
        dstColorBlendFactor: VK_BLEND_FACTOR_ONE_MINUS_SRC_ALPHA,
        colorBlendOp: VK_BLEND_OP_ADD,
        srcAlphaBlendFactor: VK_BLEND_FACTOR_ONE,
        dstAlphaBlendFactor: VK_BLEND_FACTOR_ONE_MINUS_SRC_ALPHA,
        alphaBlendOp: VK_BLEND_OP_ADD,
        colorWriteMask: VK_COLOR_COMPONENT_ALL,
    };
    let color_blend = VkPipelineColorBlendStateCreateInfo {
        sType: VK_STRUCTURE_TYPE_PIPELINE_COLOR_BLEND_STATE_CREATE_INFO,
        pNext: std::ptr::null(),
        flags: 0,
        logicOpEnable: VK_FALSE,
        logicOp: 0,
        attachmentCount: 1,
        pAttachments: &blend_att,
        blendConstants: [0.0; 4],
    };

    let dyn_states = [VK_DYNAMIC_STATE_VIEWPORT, VK_DYNAMIC_STATE_SCISSOR];
    let dynamic_state = VkPipelineDynamicStateCreateInfo {
        sType: VK_STRUCTURE_TYPE_PIPELINE_DYNAMIC_STATE_CREATE_INFO,
        pNext: std::ptr::null(),
        flags: 0,
        dynamicStateCount: 2,
        pDynamicStates: dyn_states.as_ptr(),
    };

    let info = VkGraphicsPipelineCreateInfo {
        sType: VK_STRUCTURE_TYPE_GRAPHICS_PIPELINE_CREATE_INFO,
        pNext: std::ptr::null(),
        flags: 0,
        stageCount: 2,
        pStages: stages.as_ptr(),
        pVertexInputState: &vertex_input,
        pInputAssemblyState: &input_assembly,
        pTessellationState: std::ptr::null(),
        pViewportState: &viewport_state,
        pRasterizationState: &raster,
        pMultisampleState: &multisample,
        pDepthStencilState: &depth_stencil,
        pColorBlendState: &color_blend,
        pDynamicState: &dynamic_state,
        layout,
        renderPass: render_pass,
        subpass: 0,
        basePipelineHandle: 0,
        basePipelineIndex: -1,
    };

    let mut pipe: VkPipeline = 0;
    let res = unsafe {
        (dev.vkCreateGraphicsPipelines)(device, 0, 1, &info, std::ptr::null(), &mut pipe)
    };
    if res != VK_SUCCESS {
        return Err(format!("vkCreateGraphicsPipelines failed: {res}"));
    }
    Ok(pipe)
}

fn create_instance(entry: &VkEntry) -> Result<VkInstance, String> {
    let app_name = b"LightingEngine\0".as_ptr() as *const c_char;
    let eng_name = b"LightingEngine\0".as_ptr() as *const c_char;
    let app_info = VkApplicationInfo {
        sType: VK_STRUCTURE_TYPE_APPLICATION_INFO,
        pNext: std::ptr::null(),
        pApplicationName: app_name,
        applicationVersion: vk_make_api_version(0, 1, 0, 0),
        pEngineName: eng_name,
        engineVersion: vk_make_api_version(0, 1, 0, 0),
        apiVersion: vk_make_api_version(0, 1, 1, 0),
    };

    let exts = [
        b"VK_KHR_surface\0".as_ptr() as *const c_char,
        b"VK_KHR_win32_surface\0".as_ptr() as *const c_char,
    ];

    let info = VkInstanceCreateInfo {
        sType: VK_STRUCTURE_TYPE_INSTANCE_CREATE_INFO,
        pNext: std::ptr::null(),
        flags: 0,
        pApplicationInfo: &app_info,
        enabledLayerCount: 0,
        ppEnabledLayerNames: std::ptr::null(),
        enabledExtensionCount: exts.len() as u32,
        ppEnabledExtensionNames: exts.as_ptr(),
    };

    let mut instance = std::ptr::null_mut();
    let res = unsafe { (entry.vkCreateInstance)(&info, std::ptr::null(), &mut instance) };
    if res != VK_SUCCESS || instance.is_null() {
        return Err(format!("vkCreateInstance failed: {res}"));
    }
    Ok(instance)
}

fn create_win32_surface(
    inst: &VkInstanceFns,
    instance: VkInstance,
    window: &Window,
) -> Result<VkSurfaceKHR, String> {
    let info = VkWin32SurfaceCreateInfoKHR {
        sType: VK_STRUCTURE_TYPE_WIN32_SURFACE_CREATE_INFO_KHR,
        pNext: std::ptr::null(),
        flags: 0,
        hinstance: window.hinstance,
        hwnd: window.hwnd,
    };
    let mut surface: VkSurfaceKHR = 0;
    let res = unsafe {
        (inst.vkCreateWin32SurfaceKHR)(instance, &info, std::ptr::null(), &mut surface)
    };
    if res != VK_SUCCESS {
        return Err(format!("vkCreateWin32SurfaceKHR failed: {res}"));
    }
    Ok(surface)
}

fn pick_physical_device(
    inst: &VkInstanceFns,
    instance: VkInstance,
    surface: VkSurfaceKHR,
) -> Result<(VkPhysicalDevice, u32, VkPhysicalDeviceMemoryProperties), String> {
    let mut count = 0u32;
    unsafe { (inst.vkEnumeratePhysicalDevices)(instance, &mut count, std::ptr::null_mut()) };
    if count == 0 {
        return Err("No Vulkan physical devices found".to_string());
    }
    let mut devs = vec![std::ptr::null_mut(); count as usize];
    unsafe { (inst.vkEnumeratePhysicalDevices)(instance, &mut count, devs.as_mut_ptr()) };

    let mut best: Option<(i32, VkPhysicalDevice, u32)> = None;
    for &pdev in &devs {
        let mut props: VkPhysicalDeviceProperties = unsafe { std::mem::zeroed() };
        unsafe { (inst.vkGetPhysicalDeviceProperties)(pdev, &mut props) };

        if !device_supports_swapchain(inst, pdev) {
            continue;
        }

        let mut q_count = 0u32;
        unsafe { (inst.vkGetPhysicalDeviceQueueFamilyProperties)(pdev, &mut q_count, std::ptr::null_mut()) };
        let mut q_props = vec![VkQueueFamilyProperties::default(); q_count as usize];
        unsafe { (inst.vkGetPhysicalDeviceQueueFamilyProperties)(pdev, &mut q_count, q_props.as_mut_ptr()) };

        let mut gfx_family = None;
        for (i, qp) in q_props.iter().enumerate() {
            if (qp.queueFlags & VK_QUEUE_GRAPHICS_BIT) != 0 {
                let mut present = VK_FALSE;
                unsafe {
                    (inst.vkGetPhysicalDeviceSurfaceSupportKHR)(pdev, i as u32, surface, &mut present);
                }
                if present == VK_TRUE {
                    gfx_family = Some(i as u32);
                    break;
                }
            }
        }
        let Some(qf) = gfx_family else { continue };

        let score = match props.deviceType {
            VK_PHYSICAL_DEVICE_TYPE_DISCRETE_GPU => 1000,
            VK_PHYSICAL_DEVICE_TYPE_INTEGRATED_GPU => 500,
            _ => 100,
        };
        if best.map_or(true, |(bs, _, _)| score > bs) {
            best = Some((score, pdev, qf));
        }
    }

    let (_, pdev, qf) = best.ok_or_else(|| "No suitable Vulkan GPU with graphics+present queue".to_string())?;
    let mut mem_props: VkPhysicalDeviceMemoryProperties = unsafe { std::mem::zeroed() };
    unsafe { (inst.vkGetPhysicalDeviceMemoryProperties)(pdev, &mut mem_props) };
    Ok((pdev, qf, mem_props))
}

fn device_supports_swapchain(inst: &VkInstanceFns, pdev: VkPhysicalDevice) -> bool {
    let mut count = 0u32;
    unsafe {
        (inst.vkEnumerateDeviceExtensionProperties)(pdev, std::ptr::null(), &mut count, std::ptr::null_mut());
    }
    let mut exts = vec![unsafe { std::mem::zeroed::<VkExtensionProperties>() }; count as usize];
    unsafe {
        (inst.vkEnumerateDeviceExtensionProperties)(pdev, std::ptr::null(), &mut count, exts.as_mut_ptr());
    }
    exts.iter().any(|e| {
        let s = unsafe { CStr::from_ptr(e.extensionName.as_ptr()) };
        s.to_bytes() == b"VK_KHR_swapchain"
    })
}

fn create_logical_device(
    inst: &VkInstanceFns,
    pdev: VkPhysicalDevice,
    graphics_family: u32,
) -> Result<(VkDevice, VkDeviceFns, VkQueue, bool), String> {
    let prio = 1.0f32;
    let q_info = VkDeviceQueueCreateInfo {
        sType: VK_STRUCTURE_TYPE_DEVICE_QUEUE_CREATE_INFO,
        pNext: std::ptr::null(),
        flags: 0,
        queueFamilyIndex: graphics_family,
        queueCount: 1,
        pQueuePriorities: &prio,
    };
    let exts = [b"VK_KHR_swapchain\0".as_ptr() as *const c_char];
    let mut avail_features = VkPhysicalDeviceFeatures::default();
    unsafe { (inst.vkGetPhysicalDeviceFeatures)(pdev, &mut avail_features) };
    let aniso_supported = avail_features.data[19] != 0;
    let mut features = VkPhysicalDeviceFeatures::default();
    if aniso_supported {
        features.data[19] = VK_TRUE;
    }
    let d_info = VkDeviceCreateInfo {
        sType: VK_STRUCTURE_TYPE_DEVICE_CREATE_INFO,
        pNext: std::ptr::null(),
        flags: 0,
        queueCreateInfoCount: 1,
        pQueueCreateInfos: &q_info,
        enabledLayerCount: 0,
        ppEnabledLayerNames: std::ptr::null(),
        enabledExtensionCount: exts.len() as u32,
        ppEnabledExtensionNames: exts.as_ptr(),
        pEnabledFeatures: &features,
    };

    let mut device = std::ptr::null_mut();
    let res = unsafe { (inst.vkCreateDevice)(pdev, &d_info, std::ptr::null(), &mut device) };
    if res != VK_SUCCESS || device.is_null() {
        return Err(format!("vkCreateDevice failed: {res}"));
    }
    let dev_fns = VkDeviceFns::load(inst, device)?;
    let mut queue = std::ptr::null_mut();
    unsafe { (dev_fns.vkGetDeviceQueue)(device, graphics_family, 0, &mut queue) };
    Ok((device, dev_fns, queue, aniso_supported))
}

fn pick_surface_format(formats: &[VkSurfaceFormatKHR]) -> VkSurfaceFormatKHR {
    for &f in formats {
        if f.format == VK_FORMAT_B8G8R8A8_UNORM && f.colorSpace == VK_COLOR_SPACE_SRGB_NONLINEAR_KHR {
            return f;
        }
    }
    for &f in formats {
        if f.format == VK_FORMAT_R8G8B8A8_UNORM && f.colorSpace == VK_COLOR_SPACE_SRGB_NONLINEAR_KHR {
            return f;
        }
    }
    for &f in formats {
        if f.format == VK_FORMAT_B8G8R8A8_SRGB && f.colorSpace == VK_COLOR_SPACE_SRGB_NONLINEAR_KHR {
            return f;
        }
    }
    formats.first().copied().unwrap_or(VkSurfaceFormatKHR {
        format: VK_FORMAT_B8G8R8A8_UNORM,
        colorSpace: VK_COLOR_SPACE_SRGB_NONLINEAR_KHR,
    })
}

fn create_command_pool(dev: &VkDeviceFns, device: VkDevice, qf: u32) -> Result<VkCommandPool, String> {
    let info = VkCommandPoolCreateInfo {
        sType: VK_STRUCTURE_TYPE_COMMAND_POOL_CREATE_INFO,
        pNext: std::ptr::null(),
        flags: VK_COMMAND_POOL_CREATE_RESET_COMMAND_BUFFER_BIT,
        queueFamilyIndex: qf,
    };
    let mut pool = 0;
    let res = unsafe { (dev.vkCreateCommandPool)(device, &info, std::ptr::null(), &mut pool) };
    if res != VK_SUCCESS {
        return Err(format!("vkCreateCommandPool failed: {res}"));
    }
    Ok(pool)
}

fn allocate_command_buffers(
    dev: &VkDeviceFns,
    device: VkDevice,
    pool: VkCommandPool,
) -> Result<[VkCommandBuffer; MAX_FRAMES_IN_FLIGHT], String> {
    let info = VkCommandBufferAllocateInfo {
        sType: VK_STRUCTURE_TYPE_COMMAND_BUFFER_ALLOCATE_INFO,
        pNext: std::ptr::null(),
        commandPool: pool,
        level: VK_COMMAND_BUFFER_LEVEL_PRIMARY,
        commandBufferCount: MAX_FRAMES_IN_FLIGHT as u32,
    };
    let mut bufs = [std::ptr::null_mut(); MAX_FRAMES_IN_FLIGHT];
    let res = unsafe { (dev.vkAllocateCommandBuffers)(device, &info, bufs.as_mut_ptr()) };
    if res != VK_SUCCESS {
        return Err(format!("vkAllocateCommandBuffers failed: {res}"));
    }
    Ok(bufs)
}

fn upload_selection_box_immediate(
    dev: &VkDeviceFns,
    device: VkDevice,
    queue: VkQueue,
    cmd: VkCommandBuffer,
    buffer_pool: &mut GpuBufferPool,
    mem_props: &VkPhysicalDeviceMemoryProperties,
) -> Result<(BufferSlice, BufferSlice), String> {
    let lo = -0.004f32;
    let hi = 1.004f32;
    let verts: [[f32; 3]; 8] = [
        [lo, lo, lo],
        [hi, lo, lo],
        [hi, hi, lo],
        [lo, hi, lo],
        [lo, lo, hi],
        [hi, lo, hi],
        [hi, hi, hi],
        [lo, hi, hi],
    ];
    let indices: [u32; 24] = [
        0, 1, 1, 2, 2, 3, 3, 0, // back
        4, 5, 5, 6, 6, 7, 7, 4, // front
        0, 4, 1, 5, 2, 6, 3, 7, // connectors
    ];
    upload_static_mesh_immediate(
        dev,
        device,
        queue,
        cmd,
        buffer_pool,
        mem_props,
        slice_as_bytes(&verts),
        slice_as_bytes(&indices),
    )
}

fn upload_static_mesh_immediate(
    dev: &VkDeviceFns,
    device: VkDevice,
    queue: VkQueue,
    cmd: VkCommandBuffer,
    buffer_pool: &mut GpuBufferPool,
    mem_props: &VkPhysicalDeviceMemoryProperties,
    vbytes: &[u8],
    ibytes: &[u8],
) -> Result<(BufferSlice, BufferSlice), String> {
    let cap = ((vbytes.len() + ibytes.len()) as u64 + 256).max(4096);
    let mut stg = StagingBuffer::new(dev, device, mem_props, cap)?;
    let sv = stg.push_bytes(vbytes).ok_or_else(|| "static staging overflow (verts)".to_string())?;
    let si = stg.push_bytes(ibytes).ok_or_else(|| "static staging overflow (indices)".to_string())?;
    let vbuf = buffer_pool.alloc(dev, device, vbytes.len() as u64)?;
    let ibuf = buffer_pool.alloc(dev, device, ibytes.len() as u64)?;

    let begin = VkCommandBufferBeginInfo {
        sType: VK_STRUCTURE_TYPE_COMMAND_BUFFER_BEGIN_INFO,
        pNext: std::ptr::null(),
        flags: VK_COMMAND_BUFFER_USAGE_ONE_TIME_SUBMIT_BIT,
        pInheritanceInfo: std::ptr::null(),
    };
    unsafe {
        (dev.vkResetCommandBuffer)(cmd, 0);
        (dev.vkBeginCommandBuffer)(cmd, &begin);
        let rv = VkBufferCopy { srcOffset: sv, dstOffset: vbuf.offset, size: vbytes.len() as u64 };
        let ri = VkBufferCopy { srcOffset: si, dstOffset: ibuf.offset, size: ibytes.len() as u64 };
        (dev.vkCmdCopyBuffer)(cmd, stg.buffer, vbuf.buffer, 1, &rv);
        (dev.vkCmdCopyBuffer)(cmd, stg.buffer, ibuf.buffer, 1, &ri);
        (dev.vkEndCommandBuffer)(cmd);
        let submit = VkSubmitInfo {
            sType: VK_STRUCTURE_TYPE_SUBMIT_INFO,
            pNext: std::ptr::null(),
            waitSemaphoreCount: 0,
            pWaitSemaphores: std::ptr::null(),
            pWaitDstStageMask: std::ptr::null(),
            commandBufferCount: 1,
            pCommandBuffers: &cmd,
            signalSemaphoreCount: 0,
            pSignalSemaphores: std::ptr::null(),
        };
        (dev.vkQueueSubmit)(queue, 1, &submit, 0);
        (dev.vkDeviceWaitIdle)(device);
    }
    stg.destroy(dev, device);
    Ok((vbuf, ibuf))
}

fn create_image_resource(
    dev: &VkDeviceFns,
    device: VkDevice,
    mem_props: &VkPhysicalDeviceMemoryProperties,
    extent: VkExtent2D,
    format: i32,
    usage: VkFlags,
    aspect: VkFlags,
) -> Result<ImageResource, String> {
    let info = VkImageCreateInfo {
        sType: VK_STRUCTURE_TYPE_IMAGE_CREATE_INFO,
        pNext: std::ptr::null(),
        flags: 0,
        imageType: VK_IMAGE_TYPE_2D,
        format,
        extent: VkExtent3D { width: extent.width, height: extent.height, depth: 1 },
        mipLevels: 1,
        arrayLayers: 1,
        samples: VK_SAMPLE_COUNT_1_BIT,
        tiling: VK_IMAGE_TILING_OPTIMAL,
        usage,
        sharingMode: VK_SHARING_MODE_EXCLUSIVE,
        queueFamilyIndexCount: 0,
        pQueueFamilyIndices: std::ptr::null(),
        initialLayout: VK_IMAGE_LAYOUT_UNDEFINED,
    };
    let mut image = 0;
    let res = unsafe { (dev.vkCreateImage)(device, &info, std::ptr::null(), &mut image) };
    if res != VK_SUCCESS {
        return Err(format!("vkCreateImage failed: {res}"));
    }

    let mut req = VkMemoryRequirements::default();
    unsafe { (dev.vkGetImageMemoryRequirements)(device, image, &mut req) };
    let mem_type = find_memory_type(mem_props, req.memoryTypeBits, VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT)
        .ok_or_else(|| "No device-local memory for image".to_string())?;
    let alloc = VkMemoryAllocateInfo {
        sType: VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO,
        pNext: std::ptr::null(),
        allocationSize: req.size,
        memoryTypeIndex: mem_type,
    };
    let mut memory = 0;
    let res = unsafe { (dev.vkAllocateMemory)(device, &alloc, std::ptr::null(), &mut memory) };
    if res != VK_SUCCESS {
        return Err(format!("vkAllocateMemory image failed: {res}"));
    }
    unsafe { (dev.vkBindImageMemory)(device, image, memory, 0) };
    let view = create_image_view(dev, device, image, format, aspect)?;
    Ok(ImageResource { image, memory, view })
}

fn create_image_view(
    dev: &VkDeviceFns,
    device: VkDevice,
    image: VkImage,
    format: i32,
    aspect: VkFlags,
) -> Result<VkImageView, String> {
    let info = VkImageViewCreateInfo {
        sType: VK_STRUCTURE_TYPE_IMAGE_VIEW_CREATE_INFO,
        pNext: std::ptr::null(),
        flags: 0,
        image,
        viewType: VK_IMAGE_VIEW_TYPE_2D,
        format,
        components: VkComponentMapping {
            r: VK_COMPONENT_SWIZZLE_IDENTITY,
            g: VK_COMPONENT_SWIZZLE_IDENTITY,
            b: VK_COMPONENT_SWIZZLE_IDENTITY,
            a: VK_COMPONENT_SWIZZLE_IDENTITY,
        },
        subresourceRange: VkImageSubresourceRange {
            aspectMask: aspect,
            baseMipLevel: 0,
            levelCount: 1,
            baseArrayLayer: 0,
            layerCount: 1,
        },
    };
    let mut view = 0;
    let res = unsafe { (dev.vkCreateImageView)(device, &info, std::ptr::null(), &mut view) };
    if res != VK_SUCCESS {
        return Err(format!("vkCreateImageView failed: {res}"));
    }
    Ok(view)
}

fn create_sampler(dev: &VkDeviceFns, device: VkDevice, filter: i32) -> Result<VkSampler, String> {
    let info = VkSamplerCreateInfo {
        sType: VK_STRUCTURE_TYPE_SAMPLER_CREATE_INFO,
        pNext: std::ptr::null(),
        flags: 0,
        magFilter: filter,
        minFilter: filter,
        mipmapMode: VK_SAMPLER_MIPMAP_MODE_NEAREST,
        addressModeU: VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE,
        addressModeV: VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE,
        addressModeW: VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE,
        mipLodBias: 0.0,
        anisotropyEnable: VK_FALSE,
        maxAnisotropy: 1.0,
        compareEnable: VK_FALSE,
        compareOp: VK_COMPARE_OP_ALWAYS,
        minLod: 0.0,
        maxLod: 0.0,
        borderColor: VK_BORDER_COLOR_FLOAT_OPAQUE_BLACK,
        unnormalizedCoordinates: VK_FALSE,
    };
    let mut sampler = 0;
    let res = unsafe { (dev.vkCreateSampler)(device, &info, std::ptr::null(), &mut sampler) };
    if res != VK_SUCCESS {
        return Err(format!("vkCreateSampler failed: {res}"));
    }
    Ok(sampler)
}

fn create_block_array_sampler(
    dev: &VkDeviceFns,
    device: VkDevice,
    aniso: bool,
) -> Result<VkSampler, String> {
    let info = VkSamplerCreateInfo {
        sType: VK_STRUCTURE_TYPE_SAMPLER_CREATE_INFO,
        pNext: std::ptr::null(),
        flags: 0,
        magFilter: VK_FILTER_LINEAR,
        minFilter: VK_FILTER_LINEAR,
        mipmapMode: VK_SAMPLER_MIPMAP_MODE_LINEAR,
        addressModeU: VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE,
        addressModeV: VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE,
        addressModeW: VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE,
        mipLodBias: 0.0,
        anisotropyEnable: if aniso { VK_TRUE } else { VK_FALSE },
        maxAnisotropy: if aniso { 8.0 } else { 1.0 },
        compareEnable: VK_FALSE,
        compareOp: VK_COMPARE_OP_ALWAYS,
        minLod: 0.0,
        maxLod: 5.0,
        borderColor: VK_BORDER_COLOR_FLOAT_OPAQUE_BLACK,
        unnormalizedCoordinates: VK_FALSE,
    };
    let mut sampler = 0;
    let res = unsafe { (dev.vkCreateSampler)(device, &info, std::ptr::null(), &mut sampler) };
    if res != VK_SUCCESS {
        return Err(format!("vkCreateSampler block_array failed: {res}"));
    }
    Ok(sampler)
}

fn create_color_depth_render_pass(
    dev: &VkDeviceFns,
    device: VkDevice,
    clear: bool,
) -> Result<VkRenderPass, String> {
    let atts = [
        VkAttachmentDescription {
            flags: 0,
            format: VK_FORMAT_R16G16B16A16_SFLOAT,
            samples: VK_SAMPLE_COUNT_1_BIT,
            loadOp: if clear { VK_ATTACHMENT_LOAD_OP_CLEAR } else { VK_ATTACHMENT_LOAD_OP_LOAD },
            storeOp: VK_ATTACHMENT_STORE_OP_STORE,
            stencilLoadOp: VK_ATTACHMENT_LOAD_OP_DONT_CARE,
            stencilStoreOp: VK_ATTACHMENT_STORE_OP_DONT_CARE,
            initialLayout: if clear {
                VK_IMAGE_LAYOUT_UNDEFINED
            } else {
                VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL
            },
            finalLayout: VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL,
        },
        VkAttachmentDescription {
            flags: 0,
            format: VK_FORMAT_D32_SFLOAT,
            samples: VK_SAMPLE_COUNT_1_BIT,
            loadOp: if clear { VK_ATTACHMENT_LOAD_OP_CLEAR } else { VK_ATTACHMENT_LOAD_OP_LOAD },
            storeOp: VK_ATTACHMENT_STORE_OP_STORE,
            stencilLoadOp: VK_ATTACHMENT_LOAD_OP_DONT_CARE,
            stencilStoreOp: VK_ATTACHMENT_STORE_OP_DONT_CARE,
            initialLayout: if clear {
                VK_IMAGE_LAYOUT_UNDEFINED
            } else {
                VK_IMAGE_LAYOUT_DEPTH_STENCIL_ATTACHMENT_OPTIMAL
            },
            finalLayout: VK_IMAGE_LAYOUT_DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
        },
    ];
    let color_ref = VkAttachmentReference {
        attachment: 0,
        layout: VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL,
    };
    let depth_ref = VkAttachmentReference {
        attachment: 1,
        layout: VK_IMAGE_LAYOUT_DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
    };
    let subpass = VkSubpassDescription {
        flags: 0,
        pipelineBindPoint: VK_PIPELINE_BIND_POINT_GRAPHICS,
        inputAttachmentCount: 0,
        pInputAttachments: std::ptr::null(),
        colorAttachmentCount: 1,
        pColorAttachments: &color_ref,
        pResolveAttachments: std::ptr::null(),
        pDepthStencilAttachment: &depth_ref,
        preserveAttachmentCount: 0,
        pPreserveAttachments: std::ptr::null(),
    };
    let dep = VkSubpassDependency {
        srcSubpass: VK_SUBPASS_EXTERNAL,
        dstSubpass: 0,
        srcStageMask: VK_PIPELINE_STAGE_COLOR_ATTACHMENT_OUTPUT_BIT
            | VK_PIPELINE_STAGE_EARLY_FRAGMENT_TESTS_BIT
            | VK_PIPELINE_STAGE_LATE_FRAGMENT_TESTS_BIT
            | VK_PIPELINE_STAGE_FRAGMENT_SHADER_BIT,
        dstStageMask: VK_PIPELINE_STAGE_COLOR_ATTACHMENT_OUTPUT_BIT
            | VK_PIPELINE_STAGE_EARLY_FRAGMENT_TESTS_BIT
            | VK_PIPELINE_STAGE_LATE_FRAGMENT_TESTS_BIT,
        srcAccessMask: VK_ACCESS_COLOR_ATTACHMENT_WRITE_BIT
            | VK_ACCESS_DEPTH_STENCIL_ATTACHMENT_WRITE_BIT
            | VK_ACCESS_SHADER_READ_BIT,
        dstAccessMask: VK_ACCESS_COLOR_ATTACHMENT_READ_BIT
            | VK_ACCESS_COLOR_ATTACHMENT_WRITE_BIT
            | VK_ACCESS_DEPTH_STENCIL_ATTACHMENT_READ_BIT
            | VK_ACCESS_DEPTH_STENCIL_ATTACHMENT_WRITE_BIT,
        dependencyFlags: 0,
    };
    let info = VkRenderPassCreateInfo {
        sType: VK_STRUCTURE_TYPE_RENDER_PASS_CREATE_INFO,
        pNext: std::ptr::null(),
        flags: 0,
        attachmentCount: 2,
        pAttachments: atts.as_ptr(),
        subpassCount: 1,
        pSubpasses: &subpass,
        dependencyCount: 1,
        pDependencies: &dep,
    };
    let mut rp = 0;
    let res = unsafe { (dev.vkCreateRenderPass)(device, &info, std::ptr::null(), &mut rp) };
    if res != VK_SUCCESS {
        return Err(format!("vkCreateRenderPass failed: {res}"));
    }
    Ok(rp)
}

fn create_hdr_color_only_render_pass(dev: &VkDeviceFns, device: VkDevice) -> Result<VkRenderPass, String> {
    let att = VkAttachmentDescription {
        flags: 0,
        format: VK_FORMAT_R16G16B16A16_SFLOAT,
        samples: VK_SAMPLE_COUNT_1_BIT,
        loadOp: VK_ATTACHMENT_LOAD_OP_LOAD,
        storeOp: VK_ATTACHMENT_STORE_OP_STORE,
        stencilLoadOp: VK_ATTACHMENT_LOAD_OP_DONT_CARE,
        stencilStoreOp: VK_ATTACHMENT_STORE_OP_DONT_CARE,
        initialLayout: VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL,
        finalLayout: VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL,
    };
    let color_ref = VkAttachmentReference {
        attachment: 0,
        layout: VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL,
    };
    let subpass = VkSubpassDescription {
        flags: 0,
        pipelineBindPoint: VK_PIPELINE_BIND_POINT_GRAPHICS,
        inputAttachmentCount: 0,
        pInputAttachments: std::ptr::null(),
        colorAttachmentCount: 1,
        pColorAttachments: &color_ref,
        pResolveAttachments: std::ptr::null(),
        pDepthStencilAttachment: std::ptr::null(),
        preserveAttachmentCount: 0,
        pPreserveAttachments: std::ptr::null(),
    };
    let dep = VkSubpassDependency {
        srcSubpass: VK_SUBPASS_EXTERNAL,
        dstSubpass: 0,
        srcStageMask: VK_PIPELINE_STAGE_COLOR_ATTACHMENT_OUTPUT_BIT,
        dstStageMask: VK_PIPELINE_STAGE_COLOR_ATTACHMENT_OUTPUT_BIT,
        srcAccessMask: VK_ACCESS_COLOR_ATTACHMENT_WRITE_BIT,
        dstAccessMask: VK_ACCESS_COLOR_ATTACHMENT_READ_BIT | VK_ACCESS_COLOR_ATTACHMENT_WRITE_BIT,
        dependencyFlags: 0,
    };
    let info = VkRenderPassCreateInfo {
        sType: VK_STRUCTURE_TYPE_RENDER_PASS_CREATE_INFO,
        pNext: std::ptr::null(),
        flags: 0,
        attachmentCount: 1,
        pAttachments: &att,
        subpassCount: 1,
        pSubpasses: &subpass,
        dependencyCount: 1,
        pDependencies: &dep,
    };
    let mut rp = 0;
    let res = unsafe { (dev.vkCreateRenderPass)(device, &info, std::ptr::null(), &mut rp) };
    if res != VK_SUCCESS {
        return Err(format!("vkCreateRenderPass cloud failed: {res}"));
    }
    Ok(rp)
}

fn init_images_shader_read_immediate(
    dev: &VkDeviceFns,
    device: VkDevice,
    queue: VkQueue,
    cmd: VkCommandBuffer,
    images: &[VkImage],
) -> Result<(), String> {
    if images.is_empty() {
        return Ok(());
    }
    let barriers: Vec<VkImageMemoryBarrier> = images
        .iter()
        .map(|&img| {
            img_barrier(
                img,
                VK_IMAGE_ASPECT_COLOR_BIT,
                0,
                VK_ACCESS_SHADER_READ_BIT,
                VK_IMAGE_LAYOUT_UNDEFINED,
                VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL,
            )
        })
        .collect();
    let begin = VkCommandBufferBeginInfo {
        sType: VK_STRUCTURE_TYPE_COMMAND_BUFFER_BEGIN_INFO,
        pNext: std::ptr::null(),
        flags: VK_COMMAND_BUFFER_USAGE_ONE_TIME_SUBMIT_BIT,
        pInheritanceInfo: std::ptr::null(),
    };
    unsafe {
        (dev.vkResetCommandBuffer)(cmd, 0);
        (dev.vkBeginCommandBuffer)(cmd, &begin);
        (dev.vkCmdPipelineBarrier)(
            cmd,
            VK_PIPELINE_STAGE_TOP_OF_PIPE_BIT,
            VK_PIPELINE_STAGE_FRAGMENT_SHADER_BIT,
            0,
            0,
            std::ptr::null(),
            0,
            std::ptr::null(),
            barriers.len() as u32,
            barriers.as_ptr(),
        );
        (dev.vkEndCommandBuffer)(cmd);
        let submit = VkSubmitInfo {
            sType: VK_STRUCTURE_TYPE_SUBMIT_INFO,
            pNext: std::ptr::null(),
            waitSemaphoreCount: 0,
            pWaitSemaphores: std::ptr::null(),
            pWaitDstStageMask: std::ptr::null(),
            commandBufferCount: 1,
            pCommandBuffers: &cmd,
            signalSemaphoreCount: 0,
            pSignalSemaphores: std::ptr::null(),
        };
        let res = (dev.vkQueueSubmit)(queue, 1, &submit, 0);
        if res != VK_SUCCESS {
            return Err(format!("vkQueueSubmit init TAA images failed: {res}"));
        }
        (dev.vkDeviceWaitIdle)(device);
    }
    Ok(())
}

fn create_taa_render_pass(dev: &VkDeviceFns, device: VkDevice) -> Result<VkRenderPass, String> {
    let att = VkAttachmentDescription {
        flags: 0,
        format: VK_FORMAT_R16G16B16A16_SFLOAT,
        samples: VK_SAMPLE_COUNT_1_BIT,
        loadOp: VK_ATTACHMENT_LOAD_OP_DONT_CARE,
        storeOp: VK_ATTACHMENT_STORE_OP_STORE,
        stencilLoadOp: VK_ATTACHMENT_LOAD_OP_DONT_CARE,
        stencilStoreOp: VK_ATTACHMENT_STORE_OP_DONT_CARE,
        initialLayout: VK_IMAGE_LAYOUT_UNDEFINED,
        finalLayout: VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL,
    };
    let color_ref = VkAttachmentReference {
        attachment: 0,
        layout: VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL,
    };
    let subpass = VkSubpassDescription {
        flags: 0,
        pipelineBindPoint: VK_PIPELINE_BIND_POINT_GRAPHICS,
        inputAttachmentCount: 0,
        pInputAttachments: std::ptr::null(),
        colorAttachmentCount: 1,
        pColorAttachments: &color_ref,
        pResolveAttachments: std::ptr::null(),
        pDepthStencilAttachment: std::ptr::null(),
        preserveAttachmentCount: 0,
        pPreserveAttachments: std::ptr::null(),
    };
    let deps = [
        VkSubpassDependency {
            srcSubpass: VK_SUBPASS_EXTERNAL,
            dstSubpass: 0,
            srcStageMask: VK_PIPELINE_STAGE_FRAGMENT_SHADER_BIT
                | VK_PIPELINE_STAGE_COLOR_ATTACHMENT_OUTPUT_BIT,
            dstStageMask: VK_PIPELINE_STAGE_COLOR_ATTACHMENT_OUTPUT_BIT,
            srcAccessMask: VK_ACCESS_SHADER_READ_BIT | VK_ACCESS_COLOR_ATTACHMENT_WRITE_BIT,
            dstAccessMask: VK_ACCESS_COLOR_ATTACHMENT_WRITE_BIT,
            dependencyFlags: 0,
        },
        VkSubpassDependency {
            srcSubpass: 0,
            dstSubpass: VK_SUBPASS_EXTERNAL,
            srcStageMask: VK_PIPELINE_STAGE_COLOR_ATTACHMENT_OUTPUT_BIT,
            dstStageMask: VK_PIPELINE_STAGE_FRAGMENT_SHADER_BIT,
            srcAccessMask: VK_ACCESS_COLOR_ATTACHMENT_WRITE_BIT,
            dstAccessMask: VK_ACCESS_SHADER_READ_BIT,
            dependencyFlags: 0,
        },
    ];
    let info = VkRenderPassCreateInfo {
        sType: VK_STRUCTURE_TYPE_RENDER_PASS_CREATE_INFO,
        pNext: std::ptr::null(),
        flags: 0,
        attachmentCount: 1,
        pAttachments: &att,
        subpassCount: 1,
        pSubpasses: &subpass,
        dependencyCount: deps.len() as u32,
        pDependencies: deps.as_ptr(),
    };
    let mut rp = 0;
    let res = unsafe { (dev.vkCreateRenderPass)(device, &info, std::ptr::null(), &mut rp) };
    if res != VK_SUCCESS {
        return Err(format!("vkCreateRenderPass taa failed: {res}"));
    }
    Ok(rp)
}

fn create_present_render_pass(
    dev: &VkDeviceFns,
    device: VkDevice,
    format: i32,
) -> Result<VkRenderPass, String> {
    let att = VkAttachmentDescription {
        flags: 0,
        format,
        samples: VK_SAMPLE_COUNT_1_BIT,
        loadOp: VK_ATTACHMENT_LOAD_OP_DONT_CARE,
        storeOp: VK_ATTACHMENT_STORE_OP_STORE,
        stencilLoadOp: VK_ATTACHMENT_LOAD_OP_DONT_CARE,
        stencilStoreOp: VK_ATTACHMENT_STORE_OP_DONT_CARE,
        initialLayout: VK_IMAGE_LAYOUT_UNDEFINED,
        finalLayout: VK_IMAGE_LAYOUT_PRESENT_SRC_KHR,
    };
    let color_ref = VkAttachmentReference {
        attachment: 0,
        layout: VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL,
    };
    let subpass = VkSubpassDescription {
        flags: 0,
        pipelineBindPoint: VK_PIPELINE_BIND_POINT_GRAPHICS,
        inputAttachmentCount: 0,
        pInputAttachments: std::ptr::null(),
        colorAttachmentCount: 1,
        pColorAttachments: &color_ref,
        pResolveAttachments: std::ptr::null(),
        pDepthStencilAttachment: std::ptr::null(),
        preserveAttachmentCount: 0,
        pPreserveAttachments: std::ptr::null(),
    };
    let dep = VkSubpassDependency {
        srcSubpass: VK_SUBPASS_EXTERNAL,
        dstSubpass: 0,
        srcStageMask: VK_PIPELINE_STAGE_COLOR_ATTACHMENT_OUTPUT_BIT,
        dstStageMask: VK_PIPELINE_STAGE_COLOR_ATTACHMENT_OUTPUT_BIT,
        srcAccessMask: 0,
        dstAccessMask: VK_ACCESS_COLOR_ATTACHMENT_WRITE_BIT,
        dependencyFlags: 0,
    };
    let info = VkRenderPassCreateInfo {
        sType: VK_STRUCTURE_TYPE_RENDER_PASS_CREATE_INFO,
        pNext: std::ptr::null(),
        flags: 0,
        attachmentCount: 1,
        pAttachments: &att,
        subpassCount: 1,
        pSubpasses: &subpass,
        dependencyCount: 1,
        pDependencies: &dep,
    };
    let mut rp = 0;
    let res = unsafe { (dev.vkCreateRenderPass)(device, &info, std::ptr::null(), &mut rp) };
    if res != VK_SUCCESS {
        return Err(format!("vkCreateRenderPass present failed: {res}"));
    }
    Ok(rp)
}

fn create_framebuffer(
    dev: &VkDeviceFns,
    device: VkDevice,
    render_pass: VkRenderPass,
    views: &[VkImageView],
    extent: VkExtent2D,
) -> Result<VkFramebuffer, String> {
    let info = VkFramebufferCreateInfo {
        sType: VK_STRUCTURE_TYPE_FRAMEBUFFER_CREATE_INFO,
        pNext: std::ptr::null(),
        flags: 0,
        renderPass: render_pass,
        attachmentCount: views.len() as u32,
        pAttachments: views.as_ptr(),
        width: extent.width,
        height: extent.height,
        layers: 1,
    };
    let mut fb = 0;
    let res = unsafe { (dev.vkCreateFramebuffer)(device, &info, std::ptr::null(), &mut fb) };
    if res != VK_SUCCESS {
        return Err(format!("vkCreateFramebuffer failed: {res}"));
    }
    Ok(fb)
}

fn create_ubo_buffers(
    dev: &VkDeviceFns,
    device: VkDevice,
    mem_props: &VkPhysicalDeviceMemoryProperties,
) -> Result<([VkBuffer; MAX_FRAMES_IN_FLIGHT], [VkDeviceMemory; MAX_FRAMES_IN_FLIGHT], [*mut u8; MAX_FRAMES_IN_FLIGHT]), String> {
    create_host_buffers(
        dev,
        device,
        mem_props,
        std::mem::size_of::<FrameUbo>() as u64,
        VK_BUFFER_USAGE_UNIFORM_BUFFER_BIT,
    )
}

fn create_host_buffers(
    dev: &VkDeviceFns,
    device: VkDevice,
    mem_props: &VkPhysicalDeviceMemoryProperties,
    size: u64,
    usage: VkFlags,
) -> Result<([VkBuffer; MAX_FRAMES_IN_FLIGHT], [VkDeviceMemory; MAX_FRAMES_IN_FLIGHT], [*mut u8; MAX_FRAMES_IN_FLIGHT]), String> {
    let mut bufs = [0; MAX_FRAMES_IN_FLIGHT];
    let mut mems = [0; MAX_FRAMES_IN_FLIGHT];
    let mut ptrs = [std::ptr::null_mut(); MAX_FRAMES_IN_FLIGHT];
    for i in 0..MAX_FRAMES_IN_FLIGHT {
        let info = VkBufferCreateInfo {
            sType: VK_STRUCTURE_TYPE_BUFFER_CREATE_INFO,
            pNext: std::ptr::null(),
            flags: 0,
            size,
            usage,
            sharingMode: VK_SHARING_MODE_EXCLUSIVE,
            queueFamilyIndexCount: 0,
            pQueueFamilyIndices: std::ptr::null(),
        };
        unsafe { (dev.vkCreateBuffer)(device, &info, std::ptr::null(), &mut bufs[i]) };
        let mut req = VkMemoryRequirements::default();
        unsafe { (dev.vkGetBufferMemoryRequirements)(device, bufs[i], &mut req) };
        let mt = find_memory_type(
            mem_props,
            req.memoryTypeBits,
            VK_MEMORY_PROPERTY_HOST_VISIBLE_BIT | VK_MEMORY_PROPERTY_HOST_COHERENT_BIT,
        )
        .ok_or_else(|| "No host-visible memory".to_string())?;
        let alloc = VkMemoryAllocateInfo {
            sType: VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO,
            pNext: std::ptr::null(),
            allocationSize: req.size,
            memoryTypeIndex: mt,
        };
        unsafe {
            (dev.vkAllocateMemory)(device, &alloc, std::ptr::null(), &mut mems[i]);
            (dev.vkBindBufferMemory)(device, bufs[i], mems[i], 0);
            let mut p = std::ptr::null_mut();
            (dev.vkMapMemory)(device, mems[i], 0, size, 0, &mut p);
            ptrs[i] = p as *mut u8;
        }
    }
    Ok((bufs, mems, ptrs))
}

#[allow(clippy::too_many_arguments)]
fn upload_ui_atlas_immediate(
    dev: &VkDeviceFns,
    device: VkDevice,
    queue: VkQueue,
    cmd: VkCommandBuffer,
    mem_props: &VkPhysicalDeviceMemoryProperties,
    width: u32,
    height: u32,
    rgba_bytes: &[u8],
) -> Result<ImageResource, String> {
    let img_res = create_image_resource(
        dev,
        device,
        mem_props,
        VkExtent2D { width, height },
        VK_FORMAT_R8G8B8A8_UNORM,
        VK_IMAGE_USAGE_TRANSFER_DST_BIT | VK_IMAGE_USAGE_SAMPLED_BIT,
        VK_IMAGE_ASPECT_COLOR_BIT,
    )?;

    let mut stg = StagingBuffer::new(dev, device, mem_props, rgba_bytes.len() as u64 + 1024)?;
    let offset = stg.push_bytes(rgba_bytes).unwrap();

    let begin = VkCommandBufferBeginInfo {
        sType: VK_STRUCTURE_TYPE_COMMAND_BUFFER_BEGIN_INFO,
        pNext: std::ptr::null(),
        flags: VK_COMMAND_BUFFER_USAGE_ONE_TIME_SUBMIT_BIT,
        pInheritanceInfo: std::ptr::null(),
    };
    let pre = img_barrier(
        img_res.image,
        VK_IMAGE_ASPECT_COLOR_BIT,
        0,
        VK_ACCESS_TRANSFER_WRITE_BIT,
        VK_IMAGE_LAYOUT_UNDEFINED,
        VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL,
    );
    let region = VkBufferImageCopy {
        bufferOffset: offset,
        bufferRowLength: 0,
        bufferImageHeight: 0,
        imageSubresource: VkImageSubresourceLayers {
            aspectMask: VK_IMAGE_ASPECT_COLOR_BIT,
            mipLevel: 0,
            baseArrayLayer: 0,
            layerCount: 1,
        },
        imageOffset: VkOffset3D::default(),
        imageExtent: VkExtent3D { width, height, depth: 1 },
    };
    let post = img_barrier(
        img_res.image,
        VK_IMAGE_ASPECT_COLOR_BIT,
        VK_ACCESS_TRANSFER_WRITE_BIT,
        VK_ACCESS_SHADER_READ_BIT,
        VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL,
        VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL,
    );

    unsafe {
        (dev.vkResetCommandBuffer)(cmd, 0);
        (dev.vkBeginCommandBuffer)(cmd, &begin);
        (dev.vkCmdPipelineBarrier)(
            cmd,
            VK_PIPELINE_STAGE_TOP_OF_PIPE_BIT,
            VK_PIPELINE_STAGE_TRANSFER_BIT,
            0,
            0,
            std::ptr::null(),
            0,
            std::ptr::null(),
            1,
            &pre,
        );
        (dev.vkCmdCopyBufferToImage)(
            cmd,
            stg.buffer,
            img_res.image,
            VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL,
            1,
            &region,
        );
        (dev.vkCmdPipelineBarrier)(
            cmd,
            VK_PIPELINE_STAGE_TRANSFER_BIT,
            VK_PIPELINE_STAGE_FRAGMENT_SHADER_BIT,
            0,
            0,
            std::ptr::null(),
            0,
            std::ptr::null(),
            1,
            &post,
        );
        (dev.vkEndCommandBuffer)(cmd);
        let submit = VkSubmitInfo {
            sType: VK_STRUCTURE_TYPE_SUBMIT_INFO,
            pNext: std::ptr::null(),
            waitSemaphoreCount: 0,
            pWaitSemaphores: std::ptr::null(),
            pWaitDstStageMask: std::ptr::null(),
            commandBufferCount: 1,
            pCommandBuffers: &cmd,
            signalSemaphoreCount: 0,
            pSignalSemaphores: std::ptr::null(),
        };
        (dev.vkQueueSubmit)(queue, 1, &submit, 0);
        (dev.vkDeviceWaitIdle)(device);
    }
    stg.destroy(dev, device);
    Ok(img_res)
}

#[allow(clippy::too_many_arguments)]
fn upload_block_atlas_array_immediate(
    dev: &VkDeviceFns,
    device: VkDevice,
    queue: VkQueue,
    cmd: VkCommandBuffer,
    mem_props: &VkPhysicalDeviceMemoryProperties,
    raw_512x1024: &[u8],
) -> Result<ImageResource, String> {
    const LAYERS: u32 = 220; // 0..110 base tiles, 110..220 emissive tiles
    const MIP_LEVELS: u32 = 6; // 32, 16, 8, 4, 2, 1

    let info = VkImageCreateInfo {
        sType: VK_STRUCTURE_TYPE_IMAGE_CREATE_INFO,
        pNext: std::ptr::null(),
        flags: 0,
        imageType: VK_IMAGE_TYPE_2D,
        format: VK_FORMAT_R8G8B8A8_UNORM,
        extent: VkExtent3D { width: 32, height: 32, depth: 1 },
        mipLevels: MIP_LEVELS,
        arrayLayers: LAYERS,
        samples: VK_SAMPLE_COUNT_1_BIT,
        tiling: VK_IMAGE_TILING_OPTIMAL,
        usage: VK_IMAGE_USAGE_TRANSFER_DST_BIT | VK_IMAGE_USAGE_SAMPLED_BIT,
        sharingMode: VK_SHARING_MODE_EXCLUSIVE,
        queueFamilyIndexCount: 0,
        pQueueFamilyIndices: std::ptr::null(),
        initialLayout: VK_IMAGE_LAYOUT_UNDEFINED,
    };
    let mut image = 0;
    let res = unsafe { (dev.vkCreateImage)(device, &info, std::ptr::null(), &mut image) };
    if res != VK_SUCCESS {
        return Err(format!("vkCreateImage block_array failed: {res}"));
    }

    let mut req = VkMemoryRequirements::default();
    unsafe { (dev.vkGetImageMemoryRequirements)(device, image, &mut req) };
    let mem_type = find_memory_type(mem_props, req.memoryTypeBits, VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT)
        .ok_or_else(|| "No device-local memory for block_array".to_string())?;
    let alloc = VkMemoryAllocateInfo {
        sType: VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO,
        pNext: std::ptr::null(),
        allocationSize: req.size,
        memoryTypeIndex: mem_type,
    };
    let mut memory = 0;
    let res = unsafe { (dev.vkAllocateMemory)(device, &alloc, std::ptr::null(), &mut memory) };
    if res != VK_SUCCESS {
        return Err(format!("vkAllocateMemory block_array failed: {res}"));
    }
    unsafe { (dev.vkBindImageMemory)(device, image, memory, 0) };

    let view_info = VkImageViewCreateInfo {
        sType: VK_STRUCTURE_TYPE_IMAGE_VIEW_CREATE_INFO,
        pNext: std::ptr::null(),
        flags: 0,
        image,
        viewType: VK_IMAGE_VIEW_TYPE_2D_ARRAY,
        format: VK_FORMAT_R8G8B8A8_UNORM,
        components: VkComponentMapping {
            r: VK_COMPONENT_SWIZZLE_IDENTITY,
            g: VK_COMPONENT_SWIZZLE_IDENTITY,
            b: VK_COMPONENT_SWIZZLE_IDENTITY,
            a: VK_COMPONENT_SWIZZLE_IDENTITY,
        },
        subresourceRange: VkImageSubresourceRange {
            aspectMask: VK_IMAGE_ASPECT_COLOR_BIT,
            baseMipLevel: 0,
            levelCount: MIP_LEVELS,
            baseArrayLayer: 0,
            layerCount: LAYERS,
        },
    };
    let mut view = 0;
    let res = unsafe { (dev.vkCreateImageView)(device, &view_info, std::ptr::null(), &mut view) };
    if res != VK_SUCCESS {
        return Err(format!("vkCreateImageView block_array failed: {res}"));
    }
    let img_res = ImageResource { image, memory, view };

    // Build pre-filtered premultiplied-linear mipmaps cleanly per layer (zero cross-tile bleeding)
    let mut stg = StagingBuffer::new(dev, device, mem_props, 4 * 1024 * 1024)?;
    let mut copies: Vec<VkBufferImageCopy> = Vec::with_capacity(MIP_LEVELS as usize);
    let mut mip_layers: [Vec<[f32; 4]>; 6] = Default::default();
    let mip_sizes = [32usize, 16, 8, 4, 2, 1];
    for m in 0..6 {
        let count = mip_sizes[m] * mip_sizes[m] * LAYERS as usize;
        mip_layers[m] = vec![[0.0; 4]; count];
    }

    for layer in 0..LAYERS as usize {
        let tile = layer % 110;
        let is_emissive = layer >= 110;
        let tx = (tile % 16) * 32;
        let ty = (if is_emissive { 512 } else { 0 }) + (tile / 16) * 32;
        let dst_off = layer * 32 * 32;
        for py in 0..32 {
            for px in 0..32 {
                let si = ((ty + py) * 512 + (tx + px)) * 4;
                let r = (raw_512x1024[si] as f32 / 255.0).powf(2.2);
                let g = (raw_512x1024[si + 1] as f32 / 255.0).powf(2.2);
                let b = (raw_512x1024[si + 2] as f32 / 255.0).powf(2.2);
                let a = raw_512x1024[si + 3] as f32 / 255.0;
                mip_layers[0][dst_off + py * 32 + px] = [r, g, b, a];
            }
        }
        for m in 1..6usize {
            let prev_w = mip_sizes[m - 1];
            let cur_w = mip_sizes[m];
            let prev_off = layer * prev_w * prev_w;
            let cur_off = layer * cur_w * cur_w;
            for py in 0..cur_w {
                for px in 0..cur_w {
                    let sx = px * 2;
                    let sy = py * 2;
                    let c00 = mip_layers[m - 1][prev_off + sy * prev_w + sx];
                    let c10 = mip_layers[m - 1][prev_off + sy * prev_w + sx + 1];
                    let c01 = mip_layers[m - 1][prev_off + (sy + 1) * prev_w + sx];
                    let c11 = mip_layers[m - 1][prev_off + (sy + 1) * prev_w + sx + 1];
                    let sum_a = c00[3] + c10[3] + c01[3] + c11[3];
                    let (r, g, b) = if sum_a > 1e-4 {
                        (
                            (c00[0] * c00[3] + c10[0] * c10[3] + c01[0] * c01[3] + c11[0] * c11[3]) / sum_a,
                            (c00[1] * c00[3] + c10[1] * c10[3] + c01[1] * c01[3] + c11[1] * c11[3]) / sum_a,
                            (c00[2] * c00[3] + c10[2] * c10[3] + c01[2] * c01[3] + c11[2] * c11[3]) / sum_a,
                        )
                    } else {
                        (
                            0.25 * (c00[0] + c10[0] + c01[0] + c11[0]),
                            0.25 * (c00[1] + c10[1] + c01[1] + c11[1]),
                            0.25 * (c00[2] + c10[2] + c01[2] + c11[2]),
                        )
                    };
                    let is_cutout = !is_emissive
                        && (tile == 56
                            || (85..=99).contains(&tile)
                            || tile == 102
                            || (106..=109).contains(&tile));
                    let a_scale = if is_cutout { 1.14 } else { 1.0 };
                    mip_layers[m][cur_off + py * cur_w + px] = [r, g, b, (sum_a * 0.25 * a_scale).min(1.0)];
                }
            }
        }
    }

    let mut level_bytes = Vec::with_capacity(32 * 32 * 4 * LAYERS as usize);
    for (m, &w) in mip_sizes.iter().enumerate() {
        level_bytes.clear();
        for &[r, g, b, a] in &mip_layers[m] {
            level_bytes.push((r.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0).round() as u8);
            level_bytes.push((g.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0).round() as u8);
            level_bytes.push((b.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0).round() as u8);
            level_bytes.push((a.clamp(0.0, 1.0) * 255.0).round() as u8);
        }
        let offset = stg.push_bytes(&level_bytes).ok_or_else(|| "block_array staging exhausted".to_string())?;
        copies.push(VkBufferImageCopy {
            bufferOffset: offset,
            bufferRowLength: 0,
            bufferImageHeight: 0,
            imageSubresource: VkImageSubresourceLayers {
                aspectMask: VK_IMAGE_ASPECT_COLOR_BIT,
                mipLevel: m as u32,
                baseArrayLayer: 0,
                layerCount: LAYERS,
            },
            imageOffset: VkOffset3D::default(),
            imageExtent: VkExtent3D { width: w as u32, height: w as u32, depth: 1 },
        });
    }

    let begin = VkCommandBufferBeginInfo {
        sType: VK_STRUCTURE_TYPE_COMMAND_BUFFER_BEGIN_INFO,
        pNext: std::ptr::null(),
        flags: VK_COMMAND_BUFFER_USAGE_ONE_TIME_SUBMIT_BIT,
        pInheritanceInfo: std::ptr::null(),
    };
    let mut pre = img_barrier(
        img_res.image,
        VK_IMAGE_ASPECT_COLOR_BIT,
        0,
        VK_ACCESS_TRANSFER_WRITE_BIT,
        VK_IMAGE_LAYOUT_UNDEFINED,
        VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL,
    );
    pre.subresourceRange.levelCount = MIP_LEVELS;
    pre.subresourceRange.layerCount = LAYERS;
    let mut post = img_barrier(
        img_res.image,
        VK_IMAGE_ASPECT_COLOR_BIT,
        VK_ACCESS_TRANSFER_WRITE_BIT,
        VK_ACCESS_SHADER_READ_BIT,
        VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL,
        VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL,
    );
    post.subresourceRange.levelCount = MIP_LEVELS;
    post.subresourceRange.layerCount = LAYERS;

    unsafe {
        (dev.vkResetCommandBuffer)(cmd, 0);
        (dev.vkBeginCommandBuffer)(cmd, &begin);
        (dev.vkCmdPipelineBarrier)(
            cmd,
            VK_PIPELINE_STAGE_TOP_OF_PIPE_BIT,
            VK_PIPELINE_STAGE_TRANSFER_BIT,
            0,
            0,
            std::ptr::null(),
            0,
            std::ptr::null(),
            1,
            &pre,
        );
        (dev.vkCmdCopyBufferToImage)(
            cmd,
            stg.buffer,
            img_res.image,
            VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL,
            copies.len() as u32,
            copies.as_ptr(),
        );
        (dev.vkCmdPipelineBarrier)(
            cmd,
            VK_PIPELINE_STAGE_TRANSFER_BIT,
            VK_PIPELINE_STAGE_FRAGMENT_SHADER_BIT,
            0,
            0,
            std::ptr::null(),
            0,
            std::ptr::null(),
            1,
            &post,
        );
        (dev.vkEndCommandBuffer)(cmd);
        let submit = VkSubmitInfo {
            sType: VK_STRUCTURE_TYPE_SUBMIT_INFO,
            pNext: std::ptr::null(),
            waitSemaphoreCount: 0,
            pWaitSemaphores: std::ptr::null(),
            pWaitDstStageMask: std::ptr::null(),
            commandBufferCount: 1,
            pCommandBuffers: &cmd,
            signalSemaphoreCount: 0,
            pSignalSemaphores: std::ptr::null(),
        };
        (dev.vkQueueSubmit)(queue, 1, &submit, 0);
        (dev.vkDeviceWaitIdle)(device);
    }
    stg.destroy(dev, device);
    Ok(img_res)
}

fn create_ubo_set_layout(dev: &VkDeviceFns, device: VkDevice) -> Result<VkDescriptorSetLayout, String> {
    let binding = VkDescriptorSetLayoutBinding {
        binding: 0,
        descriptorType: VK_DESCRIPTOR_TYPE_UNIFORM_BUFFER,
        descriptorCount: 1,
        stageFlags: VK_SHADER_STAGE_VERTEX_BIT | VK_SHADER_STAGE_FRAGMENT_BIT,
        pImmutableSamplers: std::ptr::null(),
    };
    let info = VkDescriptorSetLayoutCreateInfo {
        sType: VK_STRUCTURE_TYPE_DESCRIPTOR_SET_LAYOUT_CREATE_INFO,
        pNext: std::ptr::null(),
        flags: 0,
        bindingCount: 1,
        pBindings: &binding,
    };
    let mut layout = 0;
    let res = unsafe { (dev.vkCreateDescriptorSetLayout)(device, &info, std::ptr::null(), &mut layout) };
    if res != VK_SUCCESS {
        return Err(format!("vkCreateDescriptorSetLayout ubo failed: {res}"));
    }
    Ok(layout)
}

fn create_2tex_set_layout(dev: &VkDeviceFns, device: VkDevice) -> Result<VkDescriptorSetLayout, String> {
    let bindings = [
        VkDescriptorSetLayoutBinding {
            binding: 0,
            descriptorType: VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER,
            descriptorCount: 1,
            stageFlags: VK_SHADER_STAGE_FRAGMENT_BIT,
            pImmutableSamplers: std::ptr::null(),
        },
        VkDescriptorSetLayoutBinding {
            binding: 1,
            descriptorType: VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER,
            descriptorCount: 1,
            stageFlags: VK_SHADER_STAGE_FRAGMENT_BIT,
            pImmutableSamplers: std::ptr::null(),
        },
    ];
    let info = VkDescriptorSetLayoutCreateInfo {
        sType: VK_STRUCTURE_TYPE_DESCRIPTOR_SET_LAYOUT_CREATE_INFO,
        pNext: std::ptr::null(),
        flags: 0,
        bindingCount: 2,
        pBindings: bindings.as_ptr(),
    };
    let mut layout = 0;
    let res = unsafe { (dev.vkCreateDescriptorSetLayout)(device, &info, std::ptr::null(), &mut layout) };
    if res != VK_SUCCESS {
        return Err(format!("vkCreateDescriptorSetLayout 2tex failed: {res}"));
    }
    Ok(layout)
}

fn create_3tex_set_layout(dev: &VkDeviceFns, device: VkDevice) -> Result<VkDescriptorSetLayout, String> {
    let bindings = [
        VkDescriptorSetLayoutBinding {
            binding: 0,
            descriptorType: VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER,
            descriptorCount: 1,
            stageFlags: VK_SHADER_STAGE_FRAGMENT_BIT,
            pImmutableSamplers: std::ptr::null(),
        },
        VkDescriptorSetLayoutBinding {
            binding: 1,
            descriptorType: VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER,
            descriptorCount: 1,
            stageFlags: VK_SHADER_STAGE_FRAGMENT_BIT,
            pImmutableSamplers: std::ptr::null(),
        },
        VkDescriptorSetLayoutBinding {
            binding: 2,
            descriptorType: VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER,
            descriptorCount: 1,
            stageFlags: VK_SHADER_STAGE_FRAGMENT_BIT,
            pImmutableSamplers: std::ptr::null(),
        },
    ];
    let info = VkDescriptorSetLayoutCreateInfo {
        sType: VK_STRUCTURE_TYPE_DESCRIPTOR_SET_LAYOUT_CREATE_INFO,
        pNext: std::ptr::null(),
        flags: 0,
        bindingCount: 3,
        pBindings: bindings.as_ptr(),
    };
    let mut layout = 0;
    let res = unsafe { (dev.vkCreateDescriptorSetLayout)(device, &info, std::ptr::null(), &mut layout) };
    if res != VK_SUCCESS {
        return Err(format!("vkCreateDescriptorSetLayout 3tex failed: {res}"));
    }
    Ok(layout)
}

fn create_1tex_set_layout(dev: &VkDeviceFns, device: VkDevice) -> Result<VkDescriptorSetLayout, String> {
    let binding = VkDescriptorSetLayoutBinding {
        binding: 0,
        descriptorType: VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER,
        descriptorCount: 1,
        stageFlags: VK_SHADER_STAGE_FRAGMENT_BIT,
        pImmutableSamplers: std::ptr::null(),
    };
    let info = VkDescriptorSetLayoutCreateInfo {
        sType: VK_STRUCTURE_TYPE_DESCRIPTOR_SET_LAYOUT_CREATE_INFO,
        pNext: std::ptr::null(),
        flags: 0,
        bindingCount: 1,
        pBindings: &binding,
    };
    let mut layout = 0;
    let res = unsafe { (dev.vkCreateDescriptorSetLayout)(device, &info, std::ptr::null(), &mut layout) };
    if res != VK_SUCCESS {
        return Err(format!("vkCreateDescriptorSetLayout 1tex failed: {res}"));
    }
    Ok(layout)
}

fn create_descriptor_pool(dev: &VkDeviceFns, device: VkDevice) -> Result<VkDescriptorPool, String> {
    let sizes = [
        VkDescriptorPoolSize {
            typ: VK_DESCRIPTOR_TYPE_UNIFORM_BUFFER,
            descriptorCount: 4,
        },
        VkDescriptorPoolSize {
            typ: VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER,
            descriptorCount: 24,
        },
    ];
    let info = VkDescriptorPoolCreateInfo {
        sType: VK_STRUCTURE_TYPE_DESCRIPTOR_POOL_CREATE_INFO,
        pNext: std::ptr::null(),
        flags: 0,
        maxSets: 16,
        poolSizeCount: 2,
        pPoolSizes: sizes.as_ptr(),
    };
    let mut pool = 0;
    let res = unsafe { (dev.vkCreateDescriptorPool)(device, &info, std::ptr::null(), &mut pool) };
    if res != VK_SUCCESS {
        return Err(format!("vkCreateDescriptorPool failed: {res}"));
    }
    Ok(pool)
}

fn alloc_ubo_sets(
    dev: &VkDeviceFns,
    device: VkDevice,
    pool: VkDescriptorPool,
    layout: VkDescriptorSetLayout,
    ubos: &[VkBuffer; MAX_FRAMES_IN_FLIGHT],
) -> Result<[VkDescriptorSet; MAX_FRAMES_IN_FLIGHT], String> {
    let layouts = [layout; MAX_FRAMES_IN_FLIGHT];
    let info = VkDescriptorSetAllocateInfo {
        sType: VK_STRUCTURE_TYPE_DESCRIPTOR_SET_ALLOCATE_INFO,
        pNext: std::ptr::null(),
        descriptorPool: pool,
        descriptorSetCount: MAX_FRAMES_IN_FLIGHT as u32,
        pSetLayouts: layouts.as_ptr(),
    };
    let mut sets = [0; MAX_FRAMES_IN_FLIGHT];
    let res = unsafe { (dev.vkAllocateDescriptorSets)(device, &info, sets.as_mut_ptr()) };
    if res != VK_SUCCESS {
        return Err(format!("vkAllocateDescriptorSets ubo failed: {res}"));
    }
    for i in 0..MAX_FRAMES_IN_FLIGHT {
        let buf_info = VkDescriptorBufferInfo {
            buffer: ubos[i],
            offset: 0,
            range: std::mem::size_of::<FrameUbo>() as u64,
        };
        let write = VkWriteDescriptorSet {
            sType: VK_STRUCTURE_TYPE_WRITE_DESCRIPTOR_SET,
            pNext: std::ptr::null(),
            dstSet: sets[i],
            dstBinding: 0,
            dstArrayElement: 0,
            descriptorCount: 1,
            descriptorType: VK_DESCRIPTOR_TYPE_UNIFORM_BUFFER,
            pImageInfo: std::ptr::null(),
            pBufferInfo: &buf_info,
            pTexelBufferView: std::ptr::null(),
        };
        unsafe { (dev.vkUpdateDescriptorSets)(device, 1, &write, 0, std::ptr::null()) };
    }
    Ok(sets)
}

fn alloc_2tex_set(
    dev: &VkDeviceFns,
    device: VkDevice,
    pool: VkDescriptorPool,
    layout: VkDescriptorSetLayout,
) -> Result<VkDescriptorSet, String> {
    let info = VkDescriptorSetAllocateInfo {
        sType: VK_STRUCTURE_TYPE_DESCRIPTOR_SET_ALLOCATE_INFO,
        pNext: std::ptr::null(),
        descriptorPool: pool,
        descriptorSetCount: 1,
        pSetLayouts: &layout,
    };
    let mut set = 0;
    let res = unsafe { (dev.vkAllocateDescriptorSets)(device, &info, &mut set) };
    if res != VK_SUCCESS {
        return Err(format!("vkAllocateDescriptorSets 2tex failed: {res}"));
    }
    Ok(set)
}

fn update_2tex_set(
    dev: &VkDeviceFns,
    device: VkDevice,
    set: VkDescriptorSet,
    color_sampler: VkSampler,
    color_view: VkImageView,
    depth_sampler: VkSampler,
    depth_view: VkImageView,
) {
    let img0 = VkDescriptorImageInfo {
        sampler: color_sampler,
        imageView: color_view,
        imageLayout: VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL,
    };
    let img1 = VkDescriptorImageInfo {
        sampler: depth_sampler,
        imageView: depth_view,
        imageLayout: VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL,
    };
    let writes = [
        VkWriteDescriptorSet {
            sType: VK_STRUCTURE_TYPE_WRITE_DESCRIPTOR_SET,
            pNext: std::ptr::null(),
            dstSet: set,
            dstBinding: 0,
            dstArrayElement: 0,
            descriptorCount: 1,
            descriptorType: VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER,
            pImageInfo: &img0,
            pBufferInfo: std::ptr::null(),
            pTexelBufferView: std::ptr::null(),
        },
        VkWriteDescriptorSet {
            sType: VK_STRUCTURE_TYPE_WRITE_DESCRIPTOR_SET,
            pNext: std::ptr::null(),
            dstSet: set,
            dstBinding: 1,
            dstArrayElement: 0,
            descriptorCount: 1,
            descriptorType: VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER,
            pImageInfo: &img1,
            pBufferInfo: std::ptr::null(),
            pTexelBufferView: std::ptr::null(),
        },
    ];
    unsafe { (dev.vkUpdateDescriptorSets)(device, 2, writes.as_ptr(), 0, std::ptr::null()) };
}

fn alloc_3tex_set(
    dev: &VkDeviceFns,
    device: VkDevice,
    pool: VkDescriptorPool,
    layout: VkDescriptorSetLayout,
) -> Result<VkDescriptorSet, String> {
    alloc_2tex_set(dev, device, pool, layout)
}

#[allow(clippy::too_many_arguments)]
fn update_3tex_set(
    dev: &VkDeviceFns,
    device: VkDevice,
    set: VkDescriptorSet,
    sampler0: VkSampler,
    view0: VkImageView,
    sampler1: VkSampler,
    view1: VkImageView,
    sampler2: VkSampler,
    view2: VkImageView,
) {
    let img0 = VkDescriptorImageInfo {
        sampler: sampler0,
        imageView: view0,
        imageLayout: VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL,
    };
    let img1 = VkDescriptorImageInfo {
        sampler: sampler1,
        imageView: view1,
        imageLayout: VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL,
    };
    let img2 = VkDescriptorImageInfo {
        sampler: sampler2,
        imageView: view2,
        imageLayout: VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL,
    };
    let writes = [
        VkWriteDescriptorSet {
            sType: VK_STRUCTURE_TYPE_WRITE_DESCRIPTOR_SET,
            pNext: std::ptr::null(),
            dstSet: set,
            dstBinding: 0,
            dstArrayElement: 0,
            descriptorCount: 1,
            descriptorType: VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER,
            pImageInfo: &img0,
            pBufferInfo: std::ptr::null(),
            pTexelBufferView: std::ptr::null(),
        },
        VkWriteDescriptorSet {
            sType: VK_STRUCTURE_TYPE_WRITE_DESCRIPTOR_SET,
            pNext: std::ptr::null(),
            dstSet: set,
            dstBinding: 1,
            dstArrayElement: 0,
            descriptorCount: 1,
            descriptorType: VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER,
            pImageInfo: &img1,
            pBufferInfo: std::ptr::null(),
            pTexelBufferView: std::ptr::null(),
        },
        VkWriteDescriptorSet {
            sType: VK_STRUCTURE_TYPE_WRITE_DESCRIPTOR_SET,
            pNext: std::ptr::null(),
            dstSet: set,
            dstBinding: 2,
            dstArrayElement: 0,
            descriptorCount: 1,
            descriptorType: VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER,
            pImageInfo: &img2,
            pBufferInfo: std::ptr::null(),
            pTexelBufferView: std::ptr::null(),
        },
    ];
    unsafe { (dev.vkUpdateDescriptorSets)(device, 3, writes.as_ptr(), 0, std::ptr::null()) };
}

fn alloc_1tex_set(
    dev: &VkDeviceFns,
    device: VkDevice,
    pool: VkDescriptorPool,
    layout: VkDescriptorSetLayout,
) -> Result<VkDescriptorSet, String> {
    alloc_2tex_set(dev, device, pool, layout)
}

fn update_1tex_set(
    dev: &VkDeviceFns,
    device: VkDevice,
    set: VkDescriptorSet,
    sampler: VkSampler,
    view: VkImageView,
) {
    let img = VkDescriptorImageInfo {
        sampler,
        imageView: view,
        imageLayout: VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL,
    };
    let write = VkWriteDescriptorSet {
        sType: VK_STRUCTURE_TYPE_WRITE_DESCRIPTOR_SET,
        pNext: std::ptr::null(),
        dstSet: set,
        dstBinding: 0,
        dstArrayElement: 0,
        descriptorCount: 1,
        descriptorType: VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER,
        pImageInfo: &img,
        pBufferInfo: std::ptr::null(),
        pTexelBufferView: std::ptr::null(),
    };
    unsafe { (dev.vkUpdateDescriptorSets)(device, 1, &write, 0, std::ptr::null()) };
}

fn create_single_layout(
    dev: &VkDeviceFns,
    device: VkDevice,
    sets: &[VkDescriptorSetLayout],
    push: bool,
) -> Result<VkPipelineLayout, String> {
    let range = VkPushConstantRange {
        stageFlags: VK_SHADER_STAGE_VERTEX_BIT | VK_SHADER_STAGE_FRAGMENT_BIT,
        offset: 0,
        size: 16,
    };
    let info = VkPipelineLayoutCreateInfo {
        sType: VK_STRUCTURE_TYPE_PIPELINE_LAYOUT_CREATE_INFO,
        pNext: std::ptr::null(),
        flags: 0,
        setLayoutCount: sets.len() as u32,
        pSetLayouts: sets.as_ptr(),
        pushConstantRangeCount: if push { 1 } else { 0 },
        pPushConstantRanges: if push { &range } else { std::ptr::null() },
    };
    let mut pl = 0;
    let res = unsafe { (dev.vkCreatePipelineLayout)(device, &info, std::ptr::null(), &mut pl) };
    if res != VK_SUCCESS {
        return Err(format!("vkCreatePipelineLayout failed: {res}"));
    }
    Ok(pl)
}

fn create_pipeline_layouts(
    dev: &VkDeviceFns,
    device: VkDevice,
    ubo_layout: VkDescriptorSetLayout,
    tex_layout: VkDescriptorSetLayout,
) -> Result<(VkPipelineLayout, VkPipelineLayout, VkPipelineLayout, VkPipelineLayout), String> {
    let make = |sets: &[VkDescriptorSetLayout], push: bool| -> Result<VkPipelineLayout, String> {
        let range = VkPushConstantRange {
            stageFlags: VK_SHADER_STAGE_VERTEX_BIT | VK_SHADER_STAGE_FRAGMENT_BIT,
            offset: 0,
            size: 16,
        };
        let info = VkPipelineLayoutCreateInfo {
            sType: VK_STRUCTURE_TYPE_PIPELINE_LAYOUT_CREATE_INFO,
            pNext: std::ptr::null(),
            flags: 0,
            setLayoutCount: sets.len() as u32,
            pSetLayouts: sets.as_ptr(),
            pushConstantRangeCount: if push { 1 } else { 0 },
            pPushConstantRanges: if push { &range } else { std::ptr::null() },
        };
        let mut pl = 0;
        let res = unsafe { (dev.vkCreatePipelineLayout)(device, &info, std::ptr::null(), &mut pl) };
        if res != VK_SUCCESS {
            return Err(format!("vkCreatePipelineLayout failed: {res}"));
        }
        Ok(pl)
    };
    Ok((
        make(&[ubo_layout], false)?,
        make(&[ubo_layout], true)?,
        make(&[ubo_layout, tex_layout], false)?,
        make(&[ubo_layout, tex_layout], true)?,
    ))
}

fn create_shader_module(dev: &VkDeviceFns, device: VkDevice, spv_bytes: &[u8]) -> Result<VkShaderModule, String> {
    assert!(spv_bytes.len() % 4 == 0, "SPIR-V byte size must be 4-byte multiple");
    let words: Vec<u32> = spv_bytes
        .chunks_exact(4)
        .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect();
    let info = VkShaderModuleCreateInfo {
        sType: VK_STRUCTURE_TYPE_SHADER_MODULE_CREATE_INFO,
        pNext: std::ptr::null(),
        flags: 0,
        codeSize: spv_bytes.len(),
        pCode: words.as_ptr(),
    };
    let mut sm = 0;
    let res = unsafe { (dev.vkCreateShaderModule)(device, &info, std::ptr::null(), &mut sm) };
    if res != VK_SUCCESS {
        return Err(format!("vkCreateShaderModule failed: {res}"));
    }
    Ok(sm)
}

fn create_semaphore(dev: &VkDeviceFns, device: VkDevice) -> Result<VkSemaphore, String> {
    let info = VkSemaphoreCreateInfo {
        sType: VK_STRUCTURE_TYPE_SEMAPHORE_CREATE_INFO,
        pNext: std::ptr::null(),
        flags: 0,
    };
    let mut sem = 0;
    let res = unsafe { (dev.vkCreateSemaphore)(device, &info, std::ptr::null(), &mut sem) };
    if res != VK_SUCCESS {
        return Err(format!("vkCreateSemaphore failed: {res}"));
    }
    Ok(sem)
}

fn create_fence(dev: &VkDeviceFns, device: VkDevice, signaled: bool) -> Result<VkFence, String> {
    let info = VkFenceCreateInfo {
        sType: VK_STRUCTURE_TYPE_FENCE_CREATE_INFO,
        pNext: std::ptr::null(),
        flags: if signaled { VK_FENCE_CREATE_SIGNALED_BIT } else { 0 },
    };
    let mut fence = 0;
    let res = unsafe { (dev.vkCreateFence)(device, &info, std::ptr::null(), &mut fence) };
    if res != VK_SUCCESS {
        return Err(format!("vkCreateFence failed: {res}"));
    }
    Ok(fence)
}

fn img_barrier(
    image: VkImage,
    aspect: VkFlags,
    src_access: VkFlags,
    dst_access: VkFlags,
    old_layout: i32,
    new_layout: i32,
) -> VkImageMemoryBarrier {
    VkImageMemoryBarrier {
        sType: VK_STRUCTURE_TYPE_IMAGE_MEMORY_BARRIER,
        pNext: std::ptr::null(),
        srcAccessMask: src_access,
        dstAccessMask: dst_access,
        oldLayout: old_layout,
        newLayout: new_layout,
        srcQueueFamilyIndex: VK_QUEUE_FAMILY_IGNORED,
        dstQueueFamilyIndex: VK_QUEUE_FAMILY_IGNORED,
        image,
        subresourceRange: VkImageSubresourceRange {
            aspectMask: aspect,
            baseMipLevel: 0,
            levelCount: 1,
            baseArrayLayer: 0,
            layerCount: 1,
        },
    }
}

#[inline]
fn slice_as_bytes<T>(s: &[T]) -> &[u8] {
    unsafe { std::slice::from_raw_parts(s.as_ptr() as *const u8, std::mem::size_of_val(s)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::size_of;

    #[test]
    fn frame_ubo_matches_std140_layout() {
        // 4 * mat4 (256B) + 20 * vec4 (320B) = 576B
        assert_eq!(size_of::<FrameUbo>(), 576);
        assert_eq!(size_of::<FrameUbo>() % 16, 0);
    }
}
