use std::path::Path;

pub struct SingleInstance(#[allow(dead_code)] imp::Guard);

impl SingleInstance {
    pub fn acquire(on_show: impl Fn() + Send + 'static) -> Option<SingleInstance> {
        imp::acquire(&crate::config_dir(), on_show).map(SingleInstance)
    }

    pub fn acquire_in(dir: &Path, on_show: impl Fn() + Send + 'static) -> Option<SingleInstance> {
        imp::acquire(dir, on_show).map(SingleInstance)
    }
}

#[cfg(unix)]
mod imp {
    use std::fs::File;
    use std::io::{BufRead, BufReader, Write};
    use std::os::fd::AsRawFd;
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    pub struct Guard {
        _lock: File,
        socket: PathBuf,
    }

    impl Drop for Guard {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.socket);
        }
    }

    pub fn acquire(dir: &Path, on_show: impl Fn() + Send + 'static) -> Option<Guard> {
        let _ = std::fs::create_dir_all(dir);
        let socket = dir.join("instance.sock");
        let lock = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(dir.join("instance.lock"))
            .ok()?;
        // SAFETY: fd належить відкритому файлу, який живе довше за виклик.
        let taken = unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0;
        if taken {
            ask_to_show(&socket);
            return None;
        }
        let _ = std::fs::remove_file(&socket);
        if let Ok(listener) = UnixListener::bind(&socket) {
            std::thread::spawn(move || {
                for stream in listener.incoming().flatten() {
                    let mut line = String::new();
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(1)));
                    if BufReader::new(stream).read_line(&mut line).is_ok() && line.trim() == "show"
                    {
                        on_show();
                    }
                }
            });
        }
        Some(Guard {
            _lock: lock,
            socket,
        })
    }

    fn ask_to_show(socket: &Path) {
        for _ in 0..20 {
            if let Ok(mut stream) = UnixStream::connect(socket) {
                let _ = stream.write_all(b"show\n");
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

#[cfg(windows)]
mod imp {
    use std::path::Path;
    use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
    use windows::Win32::System::Threading::{
        CreateEventW, INFINITE, SetEvent, WaitForSingleObject,
    };
    use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};
    use windows::core::w;

    pub struct Guard(#[allow(dead_code)] usize);

    pub fn acquire(_dir: &Path, on_show: impl Fn() + Send + 'static) -> Option<Guard> {
        // SAFETY: іменована подія створюється або відкривається, прапорці не потрібні.
        let event = unsafe { CreateEventW(None, false, false, w!("Local\\TrikiPadShow")) }.ok()?;
        // SAFETY: читаємо код помилки одразу після CreateEventW.
        let first = unsafe { GetLastError() } != ERROR_ALREADY_EXISTS;
        if !first {
            // SAFETY: handle щойно отримано і він ще чинний.
            unsafe {
                let _ = AllowSetForegroundWindow(ASFW_ANY);
                let _ = SetEvent(event);
            }
            return None;
        }
        let raw = event.0 as usize;
        std::thread::spawn(move || {
            let event = HANDLE(raw as *mut _);
            // SAFETY: handle живе, доки живе процес.
            while unsafe { WaitForSingleObject(event, INFINITE) }.0 == 0 {
                on_show();
            }
        });
        Some(Guard(raw))
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    #[cfg(unix)]
    #[test]
    fn second_copy_asks_the_first_to_show() {
        let dir = std::env::temp_dir().join(format!("triki-single-{}", std::process::id()));
        let shown = Arc::new(AtomicUsize::new(0));
        let counter = shown.clone();
        let first = SingleInstance::acquire_in(&dir, move || {
            counter.fetch_add(1, Ordering::SeqCst);
        });
        assert!(first.is_some());
        assert!(SingleInstance::acquire_in(&dir, || {}).is_none());
        let start = Instant::now();
        while shown.load(Ordering::SeqCst) == 0 && start.elapsed() < Duration::from_secs(3) {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(shown.load(Ordering::SeqCst), 1);
        drop(first);
        assert!(SingleInstance::acquire_in(&dir, || {}).is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn stale_socket_does_not_block_a_new_instance() {
        let dir = std::env::temp_dir().join(format!("triki-stale-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _ = std::os::unix::net::UnixListener::bind(dir.join("instance.sock")).unwrap();
        assert!(SingleInstance::acquire_in(&dir, || {}).is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
