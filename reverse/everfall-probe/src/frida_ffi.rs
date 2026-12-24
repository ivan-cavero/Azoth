//! The one unsafe call the binding forces.

/// Initialize Frida and return its runtime handle.
pub(crate) fn obtain() -> frida::Frida {
    // SAFETY: Frida requires its runtime to be initialized before any other call.
    #[expect(unsafe_code, reason = "frida::Frida::obtain is unsafe in the binding")]
    unsafe {
        frida::Frida::obtain()
    }
}
