//! Network by process: `winrust_common::net_trace` under this program's own session name.
pub use winrust_common::net_trace::{Session, drain, stop};

pub fn start() -> Option<Session> {
    winrust_common::net_trace::start("RTaskMgrNet")
}
