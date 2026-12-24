//! Shell-independent types for collaborative edits, focused plans and local
//! evidence retrieval. Keep terminal, provider and process I/O in weft-shell.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

// Preserve the original public CRDT path for library clients.
pub use bd_context::{context, evidence, selection, skills};
pub use bd_editor::buffer;
/// Task and receipt API, also available independently as `bd-praxis`.
pub use bd_praxis as praxis;
