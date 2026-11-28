#![allow(dead_code)]

use crate::vulkan::ffi::*;
use crate::vulkan::loader::VkDeviceFns;

const DEFAULT_SLAB_BYTES: u64 = 64 * 1024 * 1024;
const FALLBACK_SLAB_BYTES: u64 = 16 * 1024 * 1024;
const ALLOC_ALIGN: u64 = 16;

#[derive(Copy, Clone, Debug)]
struct FreeRange {
    offset: u64,
    size: u64,
}

#[derive(Clone, Debug)]
pub struct FreeListAllocator {
    capacity: u64,
    free_ranges: Vec<FreeRange>,
    used_bytes: u64,
}

impl FreeListAllocator {
    pub fn new(capacity: u64) -> Self {
        Self {
            capacity,
            free_ranges: vec![FreeRange { offset: 0, size: capacity }],
            used_bytes: 0,
        }
    }

    pub fn alloc(&mut self, size: u64) -> Option<u64> {
        let aligned = align_up(size.max(ALLOC_ALIGN), ALLOC_ALIGN);
        let mut best_idx = None;
        let mut best_size = u64::MAX;
        for (i, r) in self.free_ranges.iter().enumerate() {
            if r.size >= aligned && r.size < best_size {
                best_size = r.size;
                best_idx = Some(i);
                if r.size == aligned {
                    break;
                }
            }
        }
        let idx = best_idx?;
        let offset = self.free_ranges[idx].offset;
        if self.free_ranges[idx].size == aligned {
            self.free_ranges.remove(idx);
        } else {
            self.free_ranges[idx].offset += aligned;
            self.free_ranges[idx].size -= aligned;
        }
        self.used_bytes += aligned;
        Some(offset)
    }

    pub fn free(&mut self, offset: u64, size: u64) {
        let aligned = align_up(size.max(ALLOC_ALIGN), ALLOC_ALIGN);
        self.used_bytes = self.used_bytes.saturating_sub(aligned);

        let pos = self
            .free_ranges
            .binary_search_by_key(&offset, |r| r.offset)
            .unwrap_or_else(|e| e);
        self.free_ranges.insert(pos, FreeRange { offset, size: aligned });

        if pos + 1 < self.free_ranges.len() {
            let cur_end = self.free_ranges[pos].offset + self.free_ranges[pos].size;
            if cur_end == self.free_ranges[pos + 1].offset {
                self.free_ranges[pos].size += self.free_ranges[pos + 1].size;
                self.free_ranges.remove(pos + 1);
            }
        }
        if pos > 0 {
            let prev_end = self.free_ranges[pos - 1].offset + self.free_ranges[pos - 1].size;
            if prev_end == self.free_ranges[pos].offset {
                self.free_ranges[pos - 1].size += self.free_ranges[pos].size;
                self.free_ranges.remove(pos);
            }
        }
    }

    pub fn used(&self) -> u64 {
        self.used_bytes
    }

    pub fn capacity(&self) -> u64 {
        self.capacity
    }
}

#[derive(Copy, Clone, Debug)]
pub struct BufferSlice {
    pub slab_index: usize,
    pub buffer: VkBuffer,
    pub offset: u64,
    pub size: u64,
}

pub struct ArenaSlab {
    pub buffer: VkBuffer,
    pub memory: VkDeviceMemory,
    pub allocator: FreeListAllocator,
}

pub struct GpuBufferPool {
    slabs: Vec<ArenaSlab>,
    mem_props: VkPhysicalDeviceMemoryProperties,
    pending_frees: [Vec<BufferSlice>; 2],
}

impl GpuBufferPool {
    pub fn new(mem_props: VkPhysicalDeviceMemoryProperties) -> Self {
        Self {
            slabs: Vec::new(),
            mem_props,
            pending_frees: [Vec::new(), Vec::new()],
        }
    }

    pub fn alloc(
        &mut self,
        dev: &VkDeviceFns,
        device: VkDevice,
        size: u64,
    ) -> Result<BufferSlice, String> {
        let aligned = align_up(size.max(ALLOC_ALIGN), ALLOC_ALIGN);
        for (idx, slab) in self.slabs.iter_mut().enumerate() {
            if let Some(offset) = slab.allocator.alloc(aligned) {
                return Ok(BufferSlice {
                    slab_index: idx,
                    buffer: slab.buffer,
                    offset,
                    size: aligned,
                });
            }
        }

        let slab_size = aligned.max(DEFAULT_SLAB_BYTES);
        let slab = self.create_slab(dev, device, slab_size).or_else(|_| {
            let fallback = aligned.max(FALLBACK_SLAB_BYTES);
            self.create_slab(dev, device, fallback)
        })?;
        let idx = if let Some(free_slot) = self.slabs.iter().position(|s| s.buffer == 0) {
            self.slabs[free_slot] = slab;
            free_slot
        } else {
            let i = self.slabs.len();
            self.slabs.push(slab);
            i
        };
        let offset = self.slabs[idx]
            .allocator
            .alloc(aligned)
            .ok_or_else(|| "Fresh slab allocation failed".to_string())?;
        Ok(BufferSlice {
            slab_index: idx,
            buffer: self.slabs[idx].buffer,
            offset,
            size: aligned,
        })
    }

    pub fn defer_free(&mut self, frame_idx: usize, slice: BufferSlice) {
        self.pending_frees[frame_idx & 1].push(slice);
    }

    pub fn recycle_frame(&mut self, dev: &VkDeviceFns, device: VkDevice, frame_idx: usize) {
        for slice in self.pending_frees[frame_idx & 1].drain(..) {
            if let Some(slab) = self.slabs.get_mut(slice.slab_index) {
                slab.allocator.free(slice.offset, slice.size);
            }
        }
        self.reclaim_empty_slabs(dev, device, 1);
    }

    /// Releases completely unused GPU device-memory slabs back to Vulkan while keeping `keep_empty` warm slabs.
    pub fn reclaim_empty_slabs(&mut self, dev: &VkDeviceFns, device: VkDevice, keep_empty: usize) {
        let mut empty_live = 0usize;
        for slab in &self.slabs {
            if slab.buffer != 0 && slab.allocator.used() == 0 {
                empty_live += 1;
            }
        }
        if empty_live <= keep_empty {
            return;
        }
        let mut to_free = empty_live - keep_empty;
        for slab in &mut self.slabs {
            if to_free == 0 {
                break;
            }
            if slab.buffer != 0 && slab.allocator.used() == 0 {
                unsafe {
                    (dev.vkDestroyBuffer)(device, slab.buffer, std::ptr::null());
                    if slab.memory != 0 {
                        (dev.vkFreeMemory)(device, slab.memory, std::ptr::null());
                    }
                }
                slab.buffer = 0;
                slab.memory = 0;
                slab.allocator = FreeListAllocator::new(0);
                to_free -= 1;
            }
        }
    }

    pub fn slab_count(&self) -> usize {
        self.slabs.iter().filter(|s| s.buffer != 0).count()
    }

    pub fn used_bytes(&self) -> u64 {
        self.slabs.iter().filter(|s| s.buffer != 0).map(|s| s.allocator.used()).sum()
    }

    pub fn total_bytes(&self) -> u64 {
        self.slabs.iter().filter(|s| s.buffer != 0).map(|s| s.allocator.capacity()).sum()
    }

    fn create_slab(
        &self,
        dev: &VkDeviceFns,
        device: VkDevice,
        capacity: u64,
    ) -> Result<ArenaSlab, String> {
        let buf_info = VkBufferCreateInfo {
            sType: VK_STRUCTURE_TYPE_BUFFER_CREATE_INFO,
            pNext: std::ptr::null(),
            flags: 0,
            size: capacity,
            usage: VK_BUFFER_USAGE_VERTEX_BUFFER_BIT
                | VK_BUFFER_USAGE_INDEX_BUFFER_BIT
                | VK_BUFFER_USAGE_TRANSFER_DST_BIT,
            sharingMode: VK_SHARING_MODE_EXCLUSIVE,
            queueFamilyIndexCount: 0,
            pQueueFamilyIndices: std::ptr::null(),
        };
        let mut buffer: VkBuffer = 0;
        let res = unsafe { (dev.vkCreateBuffer)(device, &buf_info, std::ptr::null(), &mut buffer) };
        if res != VK_SUCCESS {
            return Err(format!("vkCreateBuffer slab failed: {res}"));
        }

        let mut req = VkMemoryRequirements::default();
        unsafe { (dev.vkGetBufferMemoryRequirements)(device, buffer, &mut req) };

        let mem_type = find_memory_type(
            &self.mem_props,
            req.memoryTypeBits,
            VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT,
        )
        .ok_or_else(|| "No device-local memory type for arena slab".to_string())?;

        let alloc_info = VkMemoryAllocateInfo {
            sType: VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO,
            pNext: std::ptr::null(),
            allocationSize: req.size,
            memoryTypeIndex: mem_type,
        };
        let mut memory: VkDeviceMemory = 0;
        let res = unsafe { (dev.vkAllocateMemory)(device, &alloc_info, std::ptr::null(), &mut memory) };
        if res != VK_SUCCESS {
            unsafe { (dev.vkDestroyBuffer)(device, buffer, std::ptr::null()) };
            return Err(format!("vkAllocateMemory slab failed: {res}"));
        }

        let res = unsafe { (dev.vkBindBufferMemory)(device, buffer, memory, 0) };
        if res != VK_SUCCESS {
            unsafe {
                (dev.vkDestroyBuffer)(device, buffer, std::ptr::null());
                (dev.vkFreeMemory)(device, memory, std::ptr::null());
            }
            return Err(format!("vkBindBufferMemory slab failed: {res}"));
        }

        Ok(ArenaSlab {
            buffer,
            memory,
            allocator: FreeListAllocator::new(capacity),
        })
    }

    pub fn destroy(&mut self, dev: &VkDeviceFns, device: VkDevice) {
        for slab in self.slabs.drain(..) {
            if slab.buffer != 0 {
                unsafe {
                    (dev.vkDestroyBuffer)(device, slab.buffer, std::ptr::null());
                }
            }
            if slab.memory != 0 {
                unsafe {
                    (dev.vkFreeMemory)(device, slab.memory, std::ptr::null());
                }
            }
        }
    }
}

pub struct StagingBuffer {
    pub buffer: VkBuffer,
    pub memory: VkDeviceMemory,
    pub mapped: *mut u8,
    pub capacity: u64,
    pub write_head: u64,
}

impl StagingBuffer {
    pub fn new(
        dev: &VkDeviceFns,
        device: VkDevice,
        mem_props: &VkPhysicalDeviceMemoryProperties,
        capacity: u64,
    ) -> Result<Self, String> {
        let info = VkBufferCreateInfo {
            sType: VK_STRUCTURE_TYPE_BUFFER_CREATE_INFO,
            pNext: std::ptr::null(),
            flags: 0,
            size: capacity,
            usage: VK_BUFFER_USAGE_TRANSFER_SRC_BIT,
            sharingMode: VK_SHARING_MODE_EXCLUSIVE,
            queueFamilyIndexCount: 0,
            pQueueFamilyIndices: std::ptr::null(),
        };
        let mut buffer: VkBuffer = 0;
        let res = unsafe { (dev.vkCreateBuffer)(device, &info, std::ptr::null(), &mut buffer) };
        if res != VK_SUCCESS {
            return Err(format!("vkCreateBuffer staging failed: {res}"));
        }

        let mut req = VkMemoryRequirements::default();
        unsafe { (dev.vkGetBufferMemoryRequirements)(device, buffer, &mut req) };

        let mem_type = find_memory_type(
            mem_props,
            req.memoryTypeBits,
            VK_MEMORY_PROPERTY_HOST_VISIBLE_BIT | VK_MEMORY_PROPERTY_HOST_COHERENT_BIT,
        )
        .ok_or_else(|| "No host-visible coherent memory for staging".to_string())?;

        let alloc_info = VkMemoryAllocateInfo {
            sType: VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO,
            pNext: std::ptr::null(),
            allocationSize: req.size,
            memoryTypeIndex: mem_type,
        };
        let mut memory: VkDeviceMemory = 0;
        let res = unsafe { (dev.vkAllocateMemory)(device, &alloc_info, std::ptr::null(), &mut memory) };
        if res != VK_SUCCESS {
            unsafe { (dev.vkDestroyBuffer)(device, buffer, std::ptr::null()) };
            return Err(format!("vkAllocateMemory staging failed: {res}"));
        }

        let res = unsafe { (dev.vkBindBufferMemory)(device, buffer, memory, 0) };
        if res != VK_SUCCESS {
            unsafe {
                (dev.vkDestroyBuffer)(device, buffer, std::ptr::null());
                (dev.vkFreeMemory)(device, memory, std::ptr::null());
            }
            return Err(format!("vkBindBufferMemory staging failed: {res}"));
        }

        let mut raw_ptr = std::ptr::null_mut();
        let res = unsafe { (dev.vkMapMemory)(device, memory, 0, capacity, 0, &mut raw_ptr) };
        if res != VK_SUCCESS || raw_ptr.is_null() {
            unsafe {
                (dev.vkDestroyBuffer)(device, buffer, std::ptr::null());
                (dev.vkFreeMemory)(device, memory, std::ptr::null());
            }
            return Err(format!("vkMapMemory staging failed: {res}"));
        }

        Ok(Self {
            buffer,
            memory,
            mapped: raw_ptr as *mut u8,
            capacity,
            write_head: 0,
        })
    }

    pub fn reset(&mut self) {
        self.write_head = 0;
    }

    pub fn push_bytes(&mut self, data: &[u8]) -> Option<u64> {
        let aligned_head = align_up(self.write_head, ALLOC_ALIGN);
        let needed = data.len() as u64;
        if aligned_head + needed > self.capacity {
            return None;
        }
        unsafe {
            std::ptr::copy_nonoverlapping(data.as_ptr(), self.mapped.add(aligned_head as usize), data.len());
        }
        self.write_head = aligned_head + needed;
        Some(aligned_head)
    }

    pub fn destroy(&mut self, dev: &VkDeviceFns, device: VkDevice) {
        unsafe {
            if !self.mapped.is_null() {
                (dev.vkUnmapMemory)(device, self.memory);
                self.mapped = std::ptr::null_mut();
            }
            if self.buffer != 0 {
                (dev.vkDestroyBuffer)(device, self.buffer, std::ptr::null());
                self.buffer = 0;
            }
            if self.memory != 0 {
                (dev.vkFreeMemory)(device, self.memory, std::ptr::null());
                self.memory = 0;
            }
        }
    }
}

#[inline]
pub fn align_up(v: u64, align: u64) -> u64 {
    (v + align - 1) & !(align - 1)
}

pub fn find_memory_type(
    mem_props: &VkPhysicalDeviceMemoryProperties,
    type_filter: u32,
    required_props: VkFlags,
) -> Option<u32> {
    for i in 0..mem_props.memoryTypeCount {
        let bit = 1u32 << i;
        if (type_filter & bit) != 0
            && (mem_props.memoryTypes[i as usize].propertyFlags & required_props) == required_props
        {
            return Some(i);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freelist_coalesces_adjacent_frees() {
        let mut a = FreeListAllocator::new(1024);
        let p0 = a.alloc(128).unwrap();
        let p1 = a.alloc(256).unwrap();
        let p2 = a.alloc(128).unwrap();
        assert_eq!(a.used(), 512);
        a.free(p1, 256);
        a.free(p0, 128);
        a.free(p2, 128);
        assert_eq!(a.used(), 0);
        // Should coalesce back into single 1024-byte block
        let full = a.alloc(1024);
        assert_eq!(full, Some(0));
    }
}
