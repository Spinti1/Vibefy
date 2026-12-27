//! A private, non-inheritable lifetime for the standalone radio worker.
//! The last handle closes even if the game never calls the plugin's shutdown.
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::process::Child;
use windows_sys::Win32::System::JobObjects::*;

pub fn for_worker(child: &Child) -> Option<OwnedHandle> {
    unsafe {
        let handle = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if handle.is_null() {
            return None;
        }
        let job = OwnedHandle::from_raw_handle(handle);
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if SetInformationJobObject(
            handle,
            JobObjectExtendedLimitInformation,
            (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
            std::mem::size_of_val(&limits) as u32,
        ) == 0
            || AssignProcessToJobObject(handle, child.as_raw_handle()) == 0
        {
            return None;
        }
        Some(job)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Write},
        process::{Command, Stdio},
        thread::sleep,
        time::{Duration, Instant},
    };

    #[test]
    fn closing_game_handle_stops_only_the_dummy_worker() {
        const DUMMY: &str = "VIBEFY_EXIT_TEST_CHILD";
        if std::env::var_os(DUMMY).is_some() {
            println!("worker-ready");
            std::io::stdout().flush().unwrap();
            sleep(Duration::from_secs(6));
            std::process::exit(76);
        }
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "--nocapture",
                "radio_job::tests::closing_game_handle_stops_only_the_dummy_worker",
            ])
            .env(DUMMY, "1")
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let job = for_worker(&child).expect("cannot bind test worker to private job");
        let mut output = BufReader::new(child.stdout.take().unwrap());
        assert!((&mut output)
            .lines()
            .any(|line| line.unwrap().contains("worker-ready")));
        assert!(child.try_wait().unwrap().is_none());
        let start = Instant::now();
        drop(job);
        let status = child.wait().unwrap();
        // Windows can report success when the last job handle closes.
        assert_ne!(status.code(), Some(76));
        assert!(child.try_wait().unwrap().is_some());
        assert!(start.elapsed() < Duration::from_secs(2));
    }
}
