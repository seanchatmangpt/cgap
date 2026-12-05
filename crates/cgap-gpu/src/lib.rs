//! Metal Unified Memory Zero-Copy Bridge for cgap.
//!
//! Provides zero-copy wrapping of 64-byte aligned and 16 KiB page-aligned Arrow
//! buffers (`Buf` / `MmuBuf`) directly into Apple Silicon Metal Unified Memory
//! (`MTLResourceStorageModeShared`).
//!
//! # Safety
//! Pointers wrapped into `MetalSharedBuffer` must remain valid for the lifetime
//! of the buffer reference.
//!
//! Platform gate is documented via `doc(cfg(target_os = "macos"))` so docs.rs (x86_64-linux) renders
//! the macOS-only surface with its gate visible.
#![cfg_attr(docsrs, feature(doc_cfg))]

use core::ffi::c_void;

#[cfg(target_os = "macos")]
extern "C" {
    fn cgap_metal_create_shared_buffer(bytes: *mut c_void, length: usize) -> *mut c_void;
    fn cgap_metal_release_buffer(buffer_ref: *mut c_void);
}

/// Freestanding wrapper around a zero-copy Metal Unified Memory buffer (`id<MTLBuffer>`).
#[cfg_attr(docsrs, doc(cfg(target_os = "macos")))]
pub struct MetalSharedBuffer<'a> {
    raw: *mut c_void,
    len: usize,
    /// Ties the wrapper to the borrowed backing buffer when built via
    /// `from_buf`/`from_mmu_buf` (`'static` for `from_raw_parts`).
    _backing: core::marker::PhantomData<&'a ()>,
}

impl<'a> MetalSharedBuffer<'a> {
    /// Creates a new `MTLBuffer` wrapping existing aligned memory with zero bus copies.
    ///
    /// Returns `None` if Metal device initialization fails, length is 0, or on non-macOS platforms.
    ///
    /// # Safety
    /// The caller must ensure `ptr` points to at least `len` initialized bytes
    /// and that `ptr` remains valid and unmodified for the lifetime of this buffer.
    pub unsafe fn from_raw_parts(ptr: *const u8, len: usize) -> Option<Self> {
        if ptr.is_null() || len == 0 {
            return None;
        }

        #[cfg(target_os = "macos")]
        {
            let raw = cgap_metal_create_shared_buffer(ptr as *mut c_void, len);
            if raw.is_null() {
                None
            } else {
                Some(Self {
                    raw,
                    len,
                    _backing: core::marker::PhantomData,
                })
            }
        }

        #[cfg(not(target_os = "macos"))]
        {
            let _ = ptr;
            let _ = len;
            None
        }
    }

    /// Wraps an `cgap_arrow::Buf` with zero memory copies.
    #[inline]
    pub fn from_buf(buf: &'a cgap_arrow::Buf) -> Option<Self> {
        unsafe { Self::from_raw_parts(buf.as_ptr(), buf.len()) }
    }

    /// Wraps an `cgap_arrow::mmu_arena::MmuBuf` with zero memory copies.
    #[inline]
    pub fn from_mmu_buf(buf: &'a cgap_arrow::mmu_arena::MmuBuf) -> Option<Self> {
        unsafe { Self::from_raw_parts(buf.as_ptr(), buf.len()) }
    }

    /// Returns the length of the wrapped buffer in bytes.
    #[inline]
    pub fn len(&self) -> usize {
        self.len
    }

    /// Returns true if the wrapped buffer is empty.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Raw pointer to the underlying Metal buffer handle (`id<MTLBuffer>`).
    #[inline]
    pub fn raw_handle(&self) -> *mut c_void {
        self.raw
    }
}

impl Drop for MetalSharedBuffer<'_> {
    fn drop(&mut self) {
        #[cfg(target_os = "macos")]
        if !self.raw.is_null() {
            unsafe {
                cgap_metal_release_buffer(self.raw);
            }
            self.raw = core::ptr::null_mut();
        }

        #[cfg(not(target_os = "macos"))]
        {
            self.raw = core::ptr::null_mut();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cgap_arrow::Buf;

    #[test]
    fn test_metal_shared_buffer_zero_copy() {
        let mut buf = Buf::new(16384);
        for (i, byte) in buf.as_mut_slice().iter_mut().enumerate() {
            *byte = (i & 0xff) as u8;
        }

        let metal_buf = MetalSharedBuffer::from_buf(&buf);
        assert!(
            metal_buf.is_some(),
            "Metal unified memory buffer creation failed"
        );
        let metal_buf = metal_buf.unwrap();
        assert_eq!(metal_buf.len(), buf.len());
        assert!(!metal_buf.raw_handle().is_null());
    }
}
