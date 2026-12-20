//! How other programs (the manager app, scripts) control a running ascii-wall.
//!
//! - [`protocol`]: the typed requests and replies, one JSON object per line.
//! - [`link`]: the local socket (a named pipe on Windows, a Unix socket elsewhere).
//! - [`look`]: reading and editing `look.toml` as text, keeping the user's comments.

pub mod link;
pub mod look;
pub mod protocol;

pub use link::{LinkError, request, serve};
pub use protocol::{Reply, Request, Status};
