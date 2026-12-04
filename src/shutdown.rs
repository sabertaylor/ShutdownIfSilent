use std::io;
use std::process::Command;

/// Asks the operating system to power off immediately.
#[cfg(target_os = "linux")]
pub fn power_off() -> io::Result<()> {
    // systemd-logind lets the active local user power off without root (via polkit).
    run(Command::new("systemctl").arg("poweroff"))
}

#[cfg(windows)]
pub fn power_off() -> io::Result<()> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    run(Command::new("shutdown")
        .args(["/s", "/t", "0"])
        .creation_flags(CREATE_NO_WINDOW))
}

fn run(cmd: &mut Command) -> io::Result<()> {
    let status = cmd.status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("{cmd:?} exited with {status}")))
    }
}
