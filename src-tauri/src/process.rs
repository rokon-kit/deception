//! Starting the command-line programs this app relies on.

use std::ffi::OsStr;

use rmcp::transport::child_process::process_wrap::tokio::CommandWrap;
use tokio::process::Command;

/// `CREATE_NO_WINDOW`: a desktop app that starts a command-line program would
/// otherwise open a console window for it.
#[cfg(windows)]
const NO_WINDOW: u32 = 0x0800_0000;

pub fn command(program: impl AsRef<OsStr>) -> Command {
    #[cfg_attr(not(windows), expect(unused_mut, reason = "only Windows needs an extra flag"))]
    let mut command = Command::new(program);
    #[cfg(windows)]
    command.creation_flags(NO_WINDOW);
    command
}

/// The same for a process that `rmcp` keeps running. On Windows it adds a job
/// object, which replaces plain flags, so they are given in the form it keeps.
pub fn server(program: impl AsRef<OsStr>, arguments: &[String]) -> CommandWrap {
    let mut command = command(program);
    command.args(arguments);
    #[cfg_attr(not(windows), expect(unused_mut, reason = "only Windows needs an extra flag"))]
    let mut server = CommandWrap::from(command);
    #[cfg(windows)]
    server.wrap(rmcp::transport::child_process::process_wrap::tokio::CreationFlags(NO_WINDOW));
    server
}
