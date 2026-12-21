// Nayeem Chess Engine, Rust port. Derived from Stockfish.
// Copyright (C) 2004-2026 The Stockfish developers (see AUTHORS file)
// Copyright (C) 2026 Mohamed Nayeem
// Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

//! Zeroed memory for large tables, in large pages if the system provides them.

use std::ops::{Deref, DerefMut};
use std::ptr::NonNull;

/// Types for which memory filled with zero bytes is a valid value.
///
/// # Safety
/// The type must have no references or pointers and nothing to drop.
pub unsafe trait Zeroed {}

// SAFETY: Zero is a valid value of these types.
unsafe impl Zeroed for std::sync::atomic::AtomicI16 {}
unsafe impl<T: Zeroed, const N: usize> Zeroed for [T; N] {}

/// A slice in its own allocation.
pub struct Buffer<T: Zeroed> {
    ptr: NonNull<T>,
    len: usize,
}

// SAFETY: The buffer owns its elements, like a boxed slice.
unsafe impl<T: Zeroed + Send> Send for Buffer<T> {}
unsafe impl<T: Zeroed + Sync> Sync for Buffer<T> {}

impl<T: Zeroed> Buffer<T> {
    /// Allocates `len` zeroed elements. `None` if there is not enough memory.
    pub fn try_new(len: usize) -> Option<Buffer<T>> {
        const { assert!(size_of::<T>() > 0 && align_of::<T>() <= 4096) };
        if len == 0 {
            return Some(Buffer { ptr: NonNull::dangling(), len });
        }
        let bytes = len.checked_mul(size_of::<T>()).filter(|&n| n <= isize::MAX as usize / 2)?;
        Some(Buffer { ptr: system::allocate(bytes)?.cast(), len })
    }

    pub fn new(len: usize) -> Buffer<T> {
        Buffer::try_new(len).unwrap_or_else(|| {
            eprintln!("Failed to allocate {} bytes.", len * size_of::<T>());
            std::process::exit(1)
        })
    }
}

impl<T: Zeroed> Drop for Buffer<T> {
    fn drop(&mut self) {
        if self.len > 0 {
            // SAFETY: The memory comes from `system::allocate` with this size.
            unsafe { system::free(self.ptr.cast(), self.len * size_of::<T>()) }
        }
    }
}

impl<T: Zeroed> Deref for Buffer<T> {
    type Target = [T];
    #[inline(always)]
    fn deref(&self) -> &[T] {
        // SAFETY: The buffer owns `len` valid elements.
        unsafe { std::slice::from_raw_parts(self.ptr.as_ptr(), self.len) }
    }
}

impl<T: Zeroed> DerefMut for Buffer<T> {
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut [T] {
        // SAFETY: As above, and the buffer is borrowed exclusively.
        unsafe { std::slice::from_raw_parts_mut(self.ptr.as_ptr(), self.len) }
    }
}

/// A single large value in its own allocation.
pub struct LargeBox<T: Zeroed>(Buffer<T>);

impl<T: Zeroed> LargeBox<T> {
    pub fn new() -> LargeBox<T> {
        LargeBox(Buffer::new(1))
    }
}

impl<T: Zeroed> Deref for LargeBox<T> {
    type Target = T;
    #[inline(always)]
    fn deref(&self) -> &T {
        // SAFETY: The buffer has one element.
        unsafe { self.0.ptr.as_ref() }
    }
}

impl<T: Zeroed> DerefMut for LargeBox<T> {
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut T {
        // SAFETY: The buffer has one element and is borrowed exclusively.
        unsafe { self.0.ptr.as_mut() }
    }
}

/// Sets all elements, with several threads if there is a lot to do.
pub fn fill<T: Zeroed + Send>(slice: &mut [T], threads: usize, set: impl Fn(&mut T) + Sync) {
    const MIN_BYTES: usize = 8 << 20;
    let useful = std::mem::size_of_val(slice) / MIN_BYTES + 1;
    let chunk = slice.len().div_ceil(threads.clamp(1, useful)).max(1);
    if chunk >= slice.len() {
        return slice.iter_mut().for_each(set);
    }
    let set = &set;
    std::thread::scope(|scope| {
        for part in slice.chunks_mut(chunk) {
            scope.spawn(move || part.iter_mut().for_each(set));
        }
    });
}

/// Whether memory comes in large pages.
pub fn has_large_pages() -> bool {
    system::has_large_pages()
}

#[cfg(windows)]
mod system {
    use std::ffi::c_void;
    use std::ptr::{NonNull, null, null_mut};

    type Handle = *mut c_void;

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Luid {
        low: u32,
        high: i32,
    }

    /// TOKEN_PRIVILEGES with one entry
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Privileges {
        count: u32,
        luid: Luid,
        attributes: u32,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn VirtualAlloc(address: *mut c_void, size: usize, kind: u32, protect: u32) -> *mut c_void;
        fn VirtualFree(address: *mut c_void, size: usize, kind: u32) -> i32;
        fn GetLargePageMinimum() -> usize;
        fn GetCurrentProcess() -> Handle;
        fn CloseHandle(handle: Handle) -> i32;
        fn GetLastError() -> u32;
    }
    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn OpenProcessToken(process: Handle, access: u32, token: *mut Handle) -> i32;
        fn LookupPrivilegeValueW(system: *const u16, name: *const u16, luid: *mut Luid) -> i32;
        fn AdjustTokenPrivileges(
            token: Handle,
            disable_all: i32,
            new: *const Privileges,
            size: u32,
            old: *mut Privileges,
            old_size: *mut u32,
        ) -> i32;
    }

    const MEM_COMMIT: u32 = 0x1000;
    const MEM_RESERVE: u32 = 0x2000;
    const MEM_RELEASE: u32 = 0x8000;
    const MEM_LARGE_PAGES: u32 = 0x2000_0000;
    const PAGE_READWRITE: u32 = 4;
    const TOKEN_QUERY: u32 = 8;
    const TOKEN_ADJUST_PRIVILEGES: u32 = 32;
    const SE_PRIVILEGE_ENABLED: u32 = 2;

    /// Works only if the user has the right "Lock pages in memory".
    fn allocate_large(bytes: usize) -> Option<NonNull<c_void>> {
        // SAFETY: All pointers refer to local variables that outlive the calls,
        // and the token is closed exactly once.
        unsafe {
            let page = GetLargePageMinimum();
            if page == 0 {
                return None;
            }
            let mut token = null_mut();
            let access = TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY;
            if OpenProcessToken(GetCurrentProcess(), access, &mut token) == 0 {
                return None;
            }
            let name: Vec<u16> = "SeLockMemoryPrivilege\0".encode_utf16().collect();
            let mut new =
                Privileges { count: 1, attributes: SE_PRIVILEGE_ENABLED, ..Default::default() };
            let mut old = Privileges::default();
            let mut old_size = 0;
            let size = size_of::<Privileges>() as u32;
            let mut memory = null_mut();
            if LookupPrivilegeValueW(null(), name.as_ptr(), &mut new.luid) != 0
                && AdjustTokenPrivileges(token, 0, &new, size, &mut old, &mut old_size) != 0
                && GetLastError() == 0
            {
                let kind = MEM_RESERVE | MEM_COMMIT | MEM_LARGE_PAGES;
                let bytes = bytes.next_multiple_of(page);
                memory = VirtualAlloc(null_mut(), bytes, kind, PAGE_READWRITE);
                AdjustTokenPrivileges(token, 0, &old, 0, null_mut(), null_mut());
            }
            CloseHandle(token);
            NonNull::new(memory)
        }
    }

    pub fn allocate(bytes: usize) -> Option<NonNull<c_void>> {
        allocate_large(bytes).or_else(|| {
            let kind = MEM_RESERVE | MEM_COMMIT;
            // SAFETY: Reserves new memory, which the system fills with zeros.
            NonNull::new(unsafe { VirtualAlloc(null_mut(), bytes, kind, PAGE_READWRITE) })
        })
    }

    /// # Safety
    /// The memory must come from `allocate` and must not be used any more.
    pub unsafe fn free(memory: NonNull<c_void>, _bytes: usize) {
        // SAFETY: See above.
        let ok = unsafe { VirtualFree(memory.as_ptr(), 0, MEM_RELEASE) };
        debug_assert!(ok != 0);
    }

    pub fn has_large_pages() -> bool {
        let memory = allocate_large(1);
        if let Some(memory) = memory {
            // SAFETY: The memory was just allocated and is not used.
            unsafe { free(memory, 1) }
        }
        memory.is_some()
    }
}

#[cfg(not(windows))]
mod system {
    use std::alloc::{Layout, alloc, dealloc};
    use std::ffi::c_void;
    use std::ptr::NonNull;

    const HUGE_PAGE: usize = 2 << 20;

    fn layout(bytes: usize) -> Option<Layout> {
        let align = if bytes >= HUGE_PAGE { HUGE_PAGE } else { 4096 };
        Layout::from_size_align(bytes.next_multiple_of(align), align).ok()
    }

    pub fn allocate(bytes: usize) -> Option<NonNull<c_void>> {
        let layout = layout(bytes)?;
        // SAFETY: The size is not zero.
        let memory = NonNull::new(unsafe { alloc(layout) })?;
        #[cfg(target_os = "linux")]
        {
            const MADV_HUGEPAGE: i32 = 14;
            unsafe extern "C" {
                fn madvise(address: *mut c_void, length: usize, advice: i32) -> i32;
            }
            // SAFETY: The range was just allocated. The advice does not change
            // the content, and an error can be ignored.
            unsafe { madvise(memory.as_ptr().cast(), layout.size(), MADV_HUGEPAGE) };
        }
        // SAFETY: The memory has this size.
        unsafe { memory.as_ptr().write_bytes(0, layout.size()) };
        Some(memory.cast())
    }

    /// # Safety
    /// The memory must come from `allocate` with the same size and must not be
    /// used any more.
    pub unsafe fn free(memory: NonNull<c_void>, bytes: usize) {
        if let Some(layout) = layout(bytes) {
            // SAFETY: See above.
            unsafe { dealloc(memory.as_ptr().cast(), layout) }
        }
    }

    pub fn has_large_pages() -> bool {
        cfg!(target_os = "linux")
    }
}
