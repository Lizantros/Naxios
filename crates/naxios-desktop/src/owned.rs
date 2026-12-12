//! Keep each process tree in a separate Windows job, even across app crashes.
use std::{
    io,
    process::{Child, Command},
};
#[cfg(windows)]
mod platform {
    use super::*;
    use std::os::windows::{io::AsRawHandle, process::CommandExt};
    use windows_sys::Win32::{
        Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE},
        System::{Diagnostics::ToolHelp::*, JobObjects::*, Threading::*},
    };
    pub struct Scope(HANDLE);
    impl Drop for Scope {
        fn drop(&mut self) {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
    fn handle(h: HANDLE) -> io::Result<Scope> {
        if h.is_null() || h == INVALID_HANDLE_VALUE {
            Err(io::Error::last_os_error())
        } else {
            Ok(Scope(h))
        }
    }
    fn checked(ok: i32) -> io::Result<()> {
        if ok == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }
    pub fn spawn(cmd: &mut Command) -> io::Result<(Child, Scope)> {
        // Suspend at creation so no descendant can start before job assignment.
        unsafe {
            let job = handle(CreateJobObjectW(std::ptr::null(), std::ptr::null()))?;
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            checked(SetInformationJobObject(
                job.0,
                JobObjectExtendedLimitInformation,
                (&info as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                std::mem::size_of_val(&info) as u32,
            ))?;
            let mut child = cmd
                .creation_flags(CREATE_NO_WINDOW | CREATE_SUSPENDED)
                .spawn()?;
            let start = || -> io::Result<()> {
                checked(AssignProcessToJobObject(job.0, child.as_raw_handle()))?;
                let snapshot = handle(CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0))?;
                let mut item: THREADENTRY32 = std::mem::zeroed();
                item.dwSize = std::mem::size_of_val(&item) as u32;
                checked(Thread32First(snapshot.0, &mut item))?;
                loop {
                    if item.th32OwnerProcessID == child.id() {
                        let thread =
                            handle(OpenThread(THREAD_SUSPEND_RESUME, 0, item.th32ThreadID))?;
                        if ResumeThread(thread.0) == u32::MAX {
                            return Err(io::Error::last_os_error());
                        }
                        return Ok(());
                    }
                    checked(Thread32Next(snapshot.0, &mut item))?;
                }
            };
            if let Err(e) = start() {
                let _ = child.kill();
                let _ = child.wait();
                return Err(e);
            }
            Ok((child, job))
        }
    }
}
#[cfg(unix)]
mod platform {
    use super::*;
    use std::os::unix::process::CommandExt;
    pub struct Scope(u32);
    impl Drop for Scope {
        fn drop(&mut self) {
            let _ = Command::new("/bin/kill")
                .args(["-KILL", "--", &format!("-{}", self.0)])
                .status();
        }
    }
    pub fn spawn(cmd: &mut Command) -> io::Result<(Child, Scope)> {
        let child = cmd.process_group(0).spawn()?;
        let group = Scope(child.id());
        Ok((child, group))
    }
}
pub use platform::spawn;
