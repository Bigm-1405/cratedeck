//! Child processes that never outlive the thing that started them.

use std::io;

use tokio::process::{Child, Command};

/// A child in its own process group. Dropping it kills the whole group, so helpers the
/// child started die with it (the standalone `yt-dlp` runs itself as a second process).
pub(crate) struct ProcessGroup {
    child: Child,
    name: &'static str,
}

impl ProcessGroup {
    pub(crate) fn spawn(mut command: Command, name: &'static str) -> io::Result<Self> {
        command.process_group(0).kill_on_drop(true);
        Ok(Self {
            child: command.spawn()?,
            name,
        })
    }

    pub(crate) fn child_mut(&mut self) -> &mut Child {
        &mut self.child
    }
}

impl Drop for ProcessGroup {
    fn drop(&mut self) {
        // Once a child has been reaped its id can be reused, so only a running one is killed.
        match self.child.try_wait() {
            Ok(Some(status)) => {
                if !status.success() {
                    tracing::warn!("{} stopped early: {status}", self.name);
                }
            }
            _ => {
                let group = self
                    .child
                    .id()
                    .and_then(|id| i32::try_from(id).ok())
                    .and_then(rustix::process::Pid::from_raw);
                if let Some(group) = group {
                    let _ =
                        rustix::process::kill_process_group(group, rustix::process::Signal::KILL);
                }
                // tokio reaps the child in the background.
                let _ = self.child.start_kill();
            }
        }
    }
}
