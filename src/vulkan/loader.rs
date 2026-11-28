#![allow(non_camel_case_types, non_snake_case, dead_code)]

use crate::vulkan::ffi::*;
use crate::win32::DynamicLib;
use std::ffi::{c_char, c_void};

pub type PFN_vkGetInstanceProcAddr =
    unsafe extern "system" fn(instance: VkInstance, pName: *const c_char) -> *const c_void;
pub type PFN_vkGetDeviceProcAddr =
    unsafe extern "system" fn(device: VkDevice, pName: *const c_char) -> *const c_void;

pub struct VkEntry {
    _lib: DynamicLib,
    pub vkGetInstanceProcAddr: PFN_vkGetInstanceProcAddr,
    pub vkCreateInstance: unsafe extern "system" fn(
        *const VkInstanceCreateInfo,
        *const c_void,
        *mut VkInstance,
    ) -> VkResult,
    pub vkEnumerateInstanceExtensionProperties: unsafe extern "system" fn(
        *const c_char,
        *mut u32,
        *mut VkExtensionProperties,
    ) -> VkResult,
    pub vkEnumerateInstanceLayerProperties:
        unsafe extern "system" fn(*mut u32, *mut VkLayerProperties) -> VkResult,
}

impl VkEntry {
    pub fn load() -> Result<Self, String> {
        let lib = DynamicLib::open(b"vulkan-1.dll\0")?;
        let raw_gipa = unsafe { lib.get_proc(b"vkGetInstanceProcAddr\0") };
        if raw_gipa.is_null() {
            return Err("Failed to locate vkGetInstanceProcAddr in vulkan-1.dll".to_string());
        }
        let gipa: PFN_vkGetInstanceProcAddr = unsafe { std::mem::transmute(raw_gipa) };

        let load_global = |name: &[u8]| -> Result<*const c_void, String> {
            let p = unsafe { gipa(std::ptr::null_mut(), name.as_ptr() as *const c_char) };
            if p.is_null() {
                let s = String::from_utf8_lossy(name);
                return Err(format!("Missing Vulkan global function: {s}"));
            }
            Ok(p)
        };

        Ok(Self {
            _lib: lib,
            vkGetInstanceProcAddr: gipa,
            vkCreateInstance: unsafe {
                std::mem::transmute(load_global(b"vkCreateInstance\0")?)
            },
            vkEnumerateInstanceExtensionProperties: unsafe {
                std::mem::transmute(load_global(b"vkEnumerateInstanceExtensionProperties\0")?)
            },
            vkEnumerateInstanceLayerProperties: unsafe {
                std::mem::transmute(load_global(b"vkEnumerateInstanceLayerProperties\0")?)
            },
        })
    }
}

pub struct VkInstanceFns {
    pub vkDestroyInstance: unsafe extern "system" fn(VkInstance, *const c_void),
    pub vkEnumeratePhysicalDevices:
        unsafe extern "system" fn(VkInstance, *mut u32, *mut VkPhysicalDevice) -> VkResult,
    pub vkGetPhysicalDeviceProperties:
        unsafe extern "system" fn(VkPhysicalDevice, *mut VkPhysicalDeviceProperties),
    pub vkGetPhysicalDeviceFeatures:
        unsafe extern "system" fn(VkPhysicalDevice, *mut VkPhysicalDeviceFeatures),
    pub vkGetPhysicalDeviceMemoryProperties:
        unsafe extern "system" fn(VkPhysicalDevice, *mut VkPhysicalDeviceMemoryProperties),
    pub vkGetPhysicalDeviceQueueFamilyProperties:
        unsafe extern "system" fn(VkPhysicalDevice, *mut u32, *mut VkQueueFamilyProperties),
    pub vkEnumerateDeviceExtensionProperties: unsafe extern "system" fn(
        VkPhysicalDevice,
        *const c_char,
        *mut u32,
        *mut VkExtensionProperties,
    ) -> VkResult,
    pub vkCreateDevice: unsafe extern "system" fn(
        VkPhysicalDevice,
        *const VkDeviceCreateInfo,
        *const c_void,
        *mut VkDevice,
    ) -> VkResult,
    pub vkGetDeviceProcAddr: PFN_vkGetDeviceProcAddr,
    pub vkCreateWin32SurfaceKHR: unsafe extern "system" fn(
        VkInstance,
        *const VkWin32SurfaceCreateInfoKHR,
        *const c_void,
        *mut VkSurfaceKHR,
    ) -> VkResult,
    pub vkDestroySurfaceKHR:
        unsafe extern "system" fn(VkInstance, VkSurfaceKHR, *const c_void),
    pub vkGetPhysicalDeviceSurfaceSupportKHR:
        unsafe extern "system" fn(VkPhysicalDevice, u32, VkSurfaceKHR, *mut VkBool32) -> VkResult,
    pub vkGetPhysicalDeviceSurfaceCapabilitiesKHR: unsafe extern "system" fn(
        VkPhysicalDevice,
        VkSurfaceKHR,
        *mut VkSurfaceCapabilitiesKHR,
    ) -> VkResult,
    pub vkGetPhysicalDeviceSurfaceFormatsKHR: unsafe extern "system" fn(
        VkPhysicalDevice,
        VkSurfaceKHR,
        *mut u32,
        *mut VkSurfaceFormatKHR,
    ) -> VkResult,
    pub vkGetPhysicalDeviceSurfacePresentModesKHR: unsafe extern "system" fn(
        VkPhysicalDevice,
        VkSurfaceKHR,
        *mut u32,
        *mut i32,
    ) -> VkResult,
}

impl VkInstanceFns {
    pub fn load(entry: &VkEntry, instance: VkInstance) -> Result<Self, String> {
        let gipa = entry.vkGetInstanceProcAddr;
        let get = |name: &[u8]| -> Result<*const c_void, String> {
            let p = unsafe { gipa(instance, name.as_ptr() as *const c_char) };
            if p.is_null() {
                let s = String::from_utf8_lossy(name);
                return Err(format!("Missing Vulkan instance function: {s}"));
            }
            Ok(p)
        };
        unsafe {
            Ok(Self {
                vkDestroyInstance: std::mem::transmute(get(b"vkDestroyInstance\0")?),
                vkEnumeratePhysicalDevices: std::mem::transmute(get(
                    b"vkEnumeratePhysicalDevices\0",
                )?),
                vkGetPhysicalDeviceProperties: std::mem::transmute(get(
                    b"vkGetPhysicalDeviceProperties\0",
                )?),
                vkGetPhysicalDeviceFeatures: std::mem::transmute(get(
                    b"vkGetPhysicalDeviceFeatures\0",
                )?),
                vkGetPhysicalDeviceMemoryProperties: std::mem::transmute(get(
                    b"vkGetPhysicalDeviceMemoryProperties\0",
                )?),
                vkGetPhysicalDeviceQueueFamilyProperties: std::mem::transmute(get(
                    b"vkGetPhysicalDeviceQueueFamilyProperties\0",
                )?),
                vkEnumerateDeviceExtensionProperties: std::mem::transmute(get(
                    b"vkEnumerateDeviceExtensionProperties\0",
                )?),
                vkCreateDevice: std::mem::transmute(get(b"vkCreateDevice\0")?),
                vkGetDeviceProcAddr: std::mem::transmute(get(b"vkGetDeviceProcAddr\0")?),
                vkCreateWin32SurfaceKHR: std::mem::transmute(get(b"vkCreateWin32SurfaceKHR\0")?),
                vkDestroySurfaceKHR: std::mem::transmute(get(b"vkDestroySurfaceKHR\0")?),
                vkGetPhysicalDeviceSurfaceSupportKHR: std::mem::transmute(get(
                    b"vkGetPhysicalDeviceSurfaceSupportKHR\0",
                )?),
                vkGetPhysicalDeviceSurfaceCapabilitiesKHR: std::mem::transmute(get(
                    b"vkGetPhysicalDeviceSurfaceCapabilitiesKHR\0",
                )?),
                vkGetPhysicalDeviceSurfaceFormatsKHR: std::mem::transmute(get(
                    b"vkGetPhysicalDeviceSurfaceFormatsKHR\0",
                )?),
                vkGetPhysicalDeviceSurfacePresentModesKHR: std::mem::transmute(get(
                    b"vkGetPhysicalDeviceSurfacePresentModesKHR\0",
                )?),
            })
        }
    }
}

pub struct VkDeviceFns {
    pub vkDestroyDevice: unsafe extern "system" fn(VkDevice, *const c_void),
    pub vkDeviceWaitIdle: unsafe extern "system" fn(VkDevice) -> VkResult,
    pub vkGetDeviceQueue: unsafe extern "system" fn(VkDevice, u32, u32, *mut VkQueue),
    pub vkCreateSwapchainKHR: unsafe extern "system" fn(
        VkDevice,
        *const VkSwapchainCreateInfoKHR,
        *const c_void,
        *mut VkSwapchainKHR,
    ) -> VkResult,
    pub vkDestroySwapchainKHR:
        unsafe extern "system" fn(VkDevice, VkSwapchainKHR, *const c_void),
    pub vkGetSwapchainImagesKHR:
        unsafe extern "system" fn(VkDevice, VkSwapchainKHR, *mut u32, *mut VkImage) -> VkResult,
    pub vkAcquireNextImageKHR: unsafe extern "system" fn(
        VkDevice,
        VkSwapchainKHR,
        u64,
        VkSemaphore,
        VkFence,
        *mut u32,
    ) -> VkResult,
    pub vkQueuePresentKHR:
        unsafe extern "system" fn(VkQueue, *const VkPresentInfoKHR) -> VkResult,
    pub vkCreateBuffer: unsafe extern "system" fn(
        VkDevice,
        *const VkBufferCreateInfo,
        *const c_void,
        *mut VkBuffer,
    ) -> VkResult,
    pub vkDestroyBuffer: unsafe extern "system" fn(VkDevice, VkBuffer, *const c_void),
    pub vkGetBufferMemoryRequirements:
        unsafe extern "system" fn(VkDevice, VkBuffer, *mut VkMemoryRequirements),
    pub vkBindBufferMemory:
        unsafe extern "system" fn(VkDevice, VkBuffer, VkDeviceMemory, VkDeviceSize) -> VkResult,
    pub vkAllocateMemory: unsafe extern "system" fn(
        VkDevice,
        *const VkMemoryAllocateInfo,
        *const c_void,
        *mut VkDeviceMemory,
    ) -> VkResult,
    pub vkFreeMemory: unsafe extern "system" fn(VkDevice, VkDeviceMemory, *const c_void),
    pub vkMapMemory: unsafe extern "system" fn(
        VkDevice,
        VkDeviceMemory,
        VkDeviceSize,
        VkDeviceSize,
        VkFlags,
        *mut *mut c_void,
    ) -> VkResult,
    pub vkUnmapMemory: unsafe extern "system" fn(VkDevice, VkDeviceMemory),
    pub vkCreateImage: unsafe extern "system" fn(
        VkDevice,
        *const VkImageCreateInfo,
        *const c_void,
        *mut VkImage,
    ) -> VkResult,
    pub vkDestroyImage: unsafe extern "system" fn(VkDevice, VkImage, *const c_void),
    pub vkGetImageMemoryRequirements:
        unsafe extern "system" fn(VkDevice, VkImage, *mut VkMemoryRequirements),
    pub vkBindImageMemory:
        unsafe extern "system" fn(VkDevice, VkImage, VkDeviceMemory, VkDeviceSize) -> VkResult,
    pub vkCreateImageView: unsafe extern "system" fn(
        VkDevice,
        *const VkImageViewCreateInfo,
        *const c_void,
        *mut VkImageView,
    ) -> VkResult,
    pub vkDestroyImageView: unsafe extern "system" fn(VkDevice, VkImageView, *const c_void),
    pub vkCreateSampler: unsafe extern "system" fn(
        VkDevice,
        *const VkSamplerCreateInfo,
        *const c_void,
        *mut VkSampler,
    ) -> VkResult,
    pub vkDestroySampler: unsafe extern "system" fn(VkDevice, VkSampler, *const c_void),
    pub vkCreateRenderPass: unsafe extern "system" fn(
        VkDevice,
        *const VkRenderPassCreateInfo,
        *const c_void,
        *mut VkRenderPass,
    ) -> VkResult,
    pub vkDestroyRenderPass: unsafe extern "system" fn(VkDevice, VkRenderPass, *const c_void),
    pub vkCreateFramebuffer: unsafe extern "system" fn(
        VkDevice,
        *const VkFramebufferCreateInfo,
        *const c_void,
        *mut VkFramebuffer,
    ) -> VkResult,
    pub vkDestroyFramebuffer: unsafe extern "system" fn(VkDevice, VkFramebuffer, *const c_void),
    pub vkCreateShaderModule: unsafe extern "system" fn(
        VkDevice,
        *const VkShaderModuleCreateInfo,
        *const c_void,
        *mut VkShaderModule,
    ) -> VkResult,
    pub vkDestroyShaderModule:
        unsafe extern "system" fn(VkDevice, VkShaderModule, *const c_void),
    pub vkCreateDescriptorSetLayout: unsafe extern "system" fn(
        VkDevice,
        *const VkDescriptorSetLayoutCreateInfo,
        *const c_void,
        *mut VkDescriptorSetLayout,
    ) -> VkResult,
    pub vkDestroyDescriptorSetLayout:
        unsafe extern "system" fn(VkDevice, VkDescriptorSetLayout, *const c_void),
    pub vkCreateDescriptorPool: unsafe extern "system" fn(
        VkDevice,
        *const VkDescriptorPoolCreateInfo,
        *const c_void,
        *mut VkDescriptorPool,
    ) -> VkResult,
    pub vkDestroyDescriptorPool:
        unsafe extern "system" fn(VkDevice, VkDescriptorPool, *const c_void),
    pub vkAllocateDescriptorSets: unsafe extern "system" fn(
        VkDevice,
        *const VkDescriptorSetAllocateInfo,
        *mut VkDescriptorSet,
    ) -> VkResult,
    pub vkUpdateDescriptorSets: unsafe extern "system" fn(
        VkDevice,
        u32,
        *const VkWriteDescriptorSet,
        u32,
        *const c_void,
    ),
    pub vkCreatePipelineLayout: unsafe extern "system" fn(
        VkDevice,
        *const VkPipelineLayoutCreateInfo,
        *const c_void,
        *mut VkPipelineLayout,
    ) -> VkResult,
    pub vkDestroyPipelineLayout:
        unsafe extern "system" fn(VkDevice, VkPipelineLayout, *const c_void),
    pub vkCreateGraphicsPipelines: unsafe extern "system" fn(
        VkDevice,
        u64,
        u32,
        *const VkGraphicsPipelineCreateInfo,
        *const c_void,
        *mut VkPipeline,
    ) -> VkResult,
    pub vkDestroyPipeline: unsafe extern "system" fn(VkDevice, VkPipeline, *const c_void),
    pub vkCreateCommandPool: unsafe extern "system" fn(
        VkDevice,
        *const VkCommandPoolCreateInfo,
        *const c_void,
        *mut VkCommandPool,
    ) -> VkResult,
    pub vkDestroyCommandPool: unsafe extern "system" fn(VkDevice, VkCommandPool, *const c_void),
    pub vkAllocateCommandBuffers: unsafe extern "system" fn(
        VkDevice,
        *const VkCommandBufferAllocateInfo,
        *mut VkCommandBuffer,
    ) -> VkResult,
    pub vkResetCommandBuffer: unsafe extern "system" fn(VkCommandBuffer, VkFlags) -> VkResult,
    pub vkBeginCommandBuffer:
        unsafe extern "system" fn(VkCommandBuffer, *const VkCommandBufferBeginInfo) -> VkResult,
    pub vkEndCommandBuffer: unsafe extern "system" fn(VkCommandBuffer) -> VkResult,
    pub vkCmdBeginRenderPass:
        unsafe extern "system" fn(VkCommandBuffer, *const VkRenderPassBeginInfo, i32),
    pub vkCmdEndRenderPass: unsafe extern "system" fn(VkCommandBuffer),
    pub vkCmdBindPipeline: unsafe extern "system" fn(VkCommandBuffer, i32, VkPipeline),
    pub vkCmdSetViewport: unsafe extern "system" fn(VkCommandBuffer, u32, u32, *const VkViewport),
    pub vkCmdSetScissor: unsafe extern "system" fn(VkCommandBuffer, u32, u32, *const VkRect2D),
    pub vkCmdBindDescriptorSets: unsafe extern "system" fn(
        VkCommandBuffer,
        i32,
        VkPipelineLayout,
        u32,
        u32,
        *const VkDescriptorSet,
        u32,
        *const u32,
    ),
    pub vkCmdPushConstants:
        unsafe extern "system" fn(VkCommandBuffer, VkPipelineLayout, VkFlags, u32, u32, *const c_void),
    pub vkCmdBindVertexBuffers: unsafe extern "system" fn(
        VkCommandBuffer,
        u32,
        u32,
        *const VkBuffer,
        *const VkDeviceSize,
    ),
    pub vkCmdBindIndexBuffer:
        unsafe extern "system" fn(VkCommandBuffer, VkBuffer, VkDeviceSize, i32),
    pub vkCmdDraw: unsafe extern "system" fn(VkCommandBuffer, u32, u32, u32, u32),
    pub vkCmdDrawIndexed: unsafe extern "system" fn(VkCommandBuffer, u32, u32, u32, i32, u32),
    pub vkCmdCopyBuffer:
        unsafe extern "system" fn(VkCommandBuffer, VkBuffer, VkBuffer, u32, *const VkBufferCopy),
    pub vkCmdCopyBufferToImage: unsafe extern "system" fn(
        VkCommandBuffer,
        VkBuffer,
        VkImage,
        i32,
        u32,
        *const VkBufferImageCopy,
    ),
    pub vkCmdCopyImage: unsafe extern "system" fn(
        VkCommandBuffer,
        VkImage,
        i32,
        VkImage,
        i32,
        u32,
        *const VkImageCopy,
    ),
    pub vkCmdPipelineBarrier: unsafe extern "system" fn(
        VkCommandBuffer,
        VkFlags,
        VkFlags,
        VkFlags,
        u32,
        *const c_void,
        u32,
        *const VkBufferMemoryBarrier,
        u32,
        *const VkImageMemoryBarrier,
    ),
    pub vkCreateSemaphore: unsafe extern "system" fn(
        VkDevice,
        *const VkSemaphoreCreateInfo,
        *const c_void,
        *mut VkSemaphore,
    ) -> VkResult,
    pub vkDestroySemaphore: unsafe extern "system" fn(VkDevice, VkSemaphore, *const c_void),
    pub vkCreateFence: unsafe extern "system" fn(
        VkDevice,
        *const VkFenceCreateInfo,
        *const c_void,
        *mut VkFence,
    ) -> VkResult,
    pub vkDestroyFence: unsafe extern "system" fn(VkDevice, VkFence, *const c_void),
    pub vkWaitForFences:
        unsafe extern "system" fn(VkDevice, u32, *const VkFence, VkBool32, u64) -> VkResult,
    pub vkResetFences: unsafe extern "system" fn(VkDevice, u32, *const VkFence) -> VkResult,
    pub vkQueueSubmit:
        unsafe extern "system" fn(VkQueue, u32, *const VkSubmitInfo, VkFence) -> VkResult,
}

impl VkDeviceFns {
    pub fn load(inst: &VkInstanceFns, device: VkDevice) -> Result<Self, String> {
        let gdpa = inst.vkGetDeviceProcAddr;
        let get = |name: &[u8]| -> Result<*const c_void, String> {
            let p = unsafe { gdpa(device, name.as_ptr() as *const c_char) };
            if p.is_null() {
                let s = String::from_utf8_lossy(name);
                return Err(format!("Missing Vulkan device function: {s}"));
            }
            Ok(p)
        };
        unsafe {
            Ok(Self {
                vkDestroyDevice: std::mem::transmute(get(b"vkDestroyDevice\0")?),
                vkDeviceWaitIdle: std::mem::transmute(get(b"vkDeviceWaitIdle\0")?),
                vkGetDeviceQueue: std::mem::transmute(get(b"vkGetDeviceQueue\0")?),
                vkCreateSwapchainKHR: std::mem::transmute(get(b"vkCreateSwapchainKHR\0")?),
                vkDestroySwapchainKHR: std::mem::transmute(get(b"vkDestroySwapchainKHR\0")?),
                vkGetSwapchainImagesKHR: std::mem::transmute(get(b"vkGetSwapchainImagesKHR\0")?),
                vkAcquireNextImageKHR: std::mem::transmute(get(b"vkAcquireNextImageKHR\0")?),
                vkQueuePresentKHR: std::mem::transmute(get(b"vkQueuePresentKHR\0")?),
                vkCreateBuffer: std::mem::transmute(get(b"vkCreateBuffer\0")?),
                vkDestroyBuffer: std::mem::transmute(get(b"vkDestroyBuffer\0")?),
                vkGetBufferMemoryRequirements: std::mem::transmute(get(
                    b"vkGetBufferMemoryRequirements\0",
                )?),
                vkBindBufferMemory: std::mem::transmute(get(b"vkBindBufferMemory\0")?),
                vkAllocateMemory: std::mem::transmute(get(b"vkAllocateMemory\0")?),
                vkFreeMemory: std::mem::transmute(get(b"vkFreeMemory\0")?),
                vkMapMemory: std::mem::transmute(get(b"vkMapMemory\0")?),
                vkUnmapMemory: std::mem::transmute(get(b"vkUnmapMemory\0")?),
                vkCreateImage: std::mem::transmute(get(b"vkCreateImage\0")?),
                vkDestroyImage: std::mem::transmute(get(b"vkDestroyImage\0")?),
                vkGetImageMemoryRequirements: std::mem::transmute(get(
                    b"vkGetImageMemoryRequirements\0",
                )?),
                vkBindImageMemory: std::mem::transmute(get(b"vkBindImageMemory\0")?),
                vkCreateImageView: std::mem::transmute(get(b"vkCreateImageView\0")?),
                vkDestroyImageView: std::mem::transmute(get(b"vkDestroyImageView\0")?),
                vkCreateSampler: std::mem::transmute(get(b"vkCreateSampler\0")?),
                vkDestroySampler: std::mem::transmute(get(b"vkDestroySampler\0")?),
                vkCreateRenderPass: std::mem::transmute(get(b"vkCreateRenderPass\0")?),
                vkDestroyRenderPass: std::mem::transmute(get(b"vkDestroyRenderPass\0")?),
                vkCreateFramebuffer: std::mem::transmute(get(b"vkCreateFramebuffer\0")?),
                vkDestroyFramebuffer: std::mem::transmute(get(b"vkDestroyFramebuffer\0")?),
                vkCreateShaderModule: std::mem::transmute(get(b"vkCreateShaderModule\0")?),
                vkDestroyShaderModule: std::mem::transmute(get(b"vkDestroyShaderModule\0")?),
                vkCreateDescriptorSetLayout: std::mem::transmute(get(
                    b"vkCreateDescriptorSetLayout\0",
                )?),
                vkDestroyDescriptorSetLayout: std::mem::transmute(get(
                    b"vkDestroyDescriptorSetLayout\0",
                )?),
                vkCreateDescriptorPool: std::mem::transmute(get(b"vkCreateDescriptorPool\0")?),
                vkDestroyDescriptorPool: std::mem::transmute(get(b"vkDestroyDescriptorPool\0")?),
                vkAllocateDescriptorSets: std::mem::transmute(get(
                    b"vkAllocateDescriptorSets\0",
                )?),
                vkUpdateDescriptorSets: std::mem::transmute(get(b"vkUpdateDescriptorSets\0")?),
                vkCreatePipelineLayout: std::mem::transmute(get(b"vkCreatePipelineLayout\0")?),
                vkDestroyPipelineLayout: std::mem::transmute(get(b"vkDestroyPipelineLayout\0")?),
                vkCreateGraphicsPipelines: std::mem::transmute(get(
                    b"vkCreateGraphicsPipelines\0",
                )?),
                vkDestroyPipeline: std::mem::transmute(get(b"vkDestroyPipeline\0")?),
                vkCreateCommandPool: std::mem::transmute(get(b"vkCreateCommandPool\0")?),
                vkDestroyCommandPool: std::mem::transmute(get(b"vkDestroyCommandPool\0")?),
                vkAllocateCommandBuffers: std::mem::transmute(get(
                    b"vkAllocateCommandBuffers\0",
                )?),
                vkResetCommandBuffer: std::mem::transmute(get(b"vkResetCommandBuffer\0")?),
                vkBeginCommandBuffer: std::mem::transmute(get(b"vkBeginCommandBuffer\0")?),
                vkEndCommandBuffer: std::mem::transmute(get(b"vkEndCommandBuffer\0")?),
                vkCmdBeginRenderPass: std::mem::transmute(get(b"vkCmdBeginRenderPass\0")?),
                vkCmdEndRenderPass: std::mem::transmute(get(b"vkCmdEndRenderPass\0")?),
                vkCmdBindPipeline: std::mem::transmute(get(b"vkCmdBindPipeline\0")?),
                vkCmdSetViewport: std::mem::transmute(get(b"vkCmdSetViewport\0")?),
                vkCmdSetScissor: std::mem::transmute(get(b"vkCmdSetScissor\0")?),
                vkCmdBindDescriptorSets: std::mem::transmute(get(b"vkCmdBindDescriptorSets\0")?),
                vkCmdPushConstants: std::mem::transmute(get(b"vkCmdPushConstants\0")?),
                vkCmdBindVertexBuffers: std::mem::transmute(get(b"vkCmdBindVertexBuffers\0")?),
                vkCmdBindIndexBuffer: std::mem::transmute(get(b"vkCmdBindIndexBuffer\0")?),
                vkCmdDraw: std::mem::transmute(get(b"vkCmdDraw\0")?),
                vkCmdDrawIndexed: std::mem::transmute(get(b"vkCmdDrawIndexed\0")?),
                vkCmdCopyBuffer: std::mem::transmute(get(b"vkCmdCopyBuffer\0")?),
                vkCmdCopyBufferToImage: std::mem::transmute(get(b"vkCmdCopyBufferToImage\0")?),
                vkCmdCopyImage: std::mem::transmute(get(b"vkCmdCopyImage\0")?),
                vkCmdPipelineBarrier: std::mem::transmute(get(b"vkCmdPipelineBarrier\0")?),
                vkCreateSemaphore: std::mem::transmute(get(b"vkCreateSemaphore\0")?),
                vkDestroySemaphore: std::mem::transmute(get(b"vkDestroySemaphore\0")?),
                vkCreateFence: std::mem::transmute(get(b"vkCreateFence\0")?),
                vkDestroyFence: std::mem::transmute(get(b"vkDestroyFence\0")?),
                vkWaitForFences: std::mem::transmute(get(b"vkWaitForFences\0")?),
                vkResetFences: std::mem::transmute(get(b"vkResetFences\0")?),
                vkQueueSubmit: std::mem::transmute(get(b"vkQueueSubmit\0")?),
            })
        }
    }
}
