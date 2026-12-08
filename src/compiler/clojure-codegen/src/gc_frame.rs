//! Pure policy for selecting and emitting generated shadow-stack frames.

/// Returns whether generated code must establish a GC frame.
///
/// GC: fixed local roots always require a frame. A zero-slot function still
/// requires one when its normal result remains temporarily rooted for its caller.
pub(super) const fn needs_gc_frame(root_slot_count: usize, result_rooted: bool) -> bool {
    root_slot_count > 0 || result_rooted
}

/// Largest frame whose slots are cleared by inline stores (#473).
///
/// Larger frames call `cljn_gc_enter`, which clears them in a loop, so the
/// prologue code stays bounded.
pub(super) const INLINE_FRAME_SLOTS: usize = 16;

/// Returns whether a frame of `root_slot_count` slots is entered inline.
pub(super) const fn inline_frame_entry(root_slot_count: usize) -> bool {
    root_slot_count <= INLINE_FRAME_SLOTS
}

#[cfg(test)]
#[path = "../tests/unit/gc_frame/mod.rs"]
mod tests;
