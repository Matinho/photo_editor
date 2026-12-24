//! The web side of the editor.

mod jobs;
mod routes;

pub use jobs::ThreadRunner;
pub use routes::{router, App};
