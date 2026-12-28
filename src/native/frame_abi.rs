
impl Library {
    /// The optional data-only frame probe in a verified XY game library.
    /// Older libraries and statically linked games still get host timing.
    pub fn victor_frame(&self, out: &mut [u32]) -> Option<usize> {
        #[cfg(feature = "load")]
        {
            type Take = unsafe extern "C" fn(*mut u32, u32) -> u32;
            // SAFETY: the versioned symbol accepts a writable array of the
            // supplied length. It returns a word count and keeps no pointer.
            let take = unsafe { self._library.as_ref()?.get::<Take>(b"victor_frame_v1").ok()? };
            let n = unsafe { take(out.as_mut_ptr(), out.len().try_into().ok()?) } as usize;
            return (n > 0 && n <= out.len() && (n-1)%16 == 0).then_some(n);
        }
        #[cfg(not(feature = "load"))]
        None
    }
}
