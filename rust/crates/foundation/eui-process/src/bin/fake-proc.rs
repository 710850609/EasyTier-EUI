//! 测试用假进程桩：模拟长驻、忽略 SIGTERM、派生子进程、监听 TCP 端口、立即退出。

use std::io::Read;
use std::net::TcpListener;
use std::time::Duration;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mode = args.get(1).map(String::as_str).unwrap_or("");
    match mode {
        "sleep" => {
            let secs: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(30);
            std::thread::sleep(Duration::from_secs(secs));
        }
        #[cfg(unix)]
        "ignore-term" => {
            let secs: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(30);
            unsafe {
                libc::signal(libc::SIGTERM, libc::SIG_IGN);
            }
            std::thread::sleep(Duration::from_secs(secs));
        }
        "spawn-child" => {
            let secs: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(30);
            let self_exe = std::env::current_exe().unwrap();
            let mut child = std::process::Command::new(self_exe)
                .arg("sleep")
                .arg(secs.to_string())
                .spawn()
                .unwrap();
            // 若父进程收到外部信号先退出，子进程也会随进程树被清理。
            std::thread::sleep(Duration::from_millis(200));
            eprintln!("child_pid={}", child.id());
            let _ = child.wait();
        }
        "port-server" => {
            let port: u16 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(0);
            let secs: u64 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(30);
            let listener = TcpListener::bind(("127.0.0.1", port)).unwrap();
            let _ = listener.set_nonblocking(true);
            let start = std::time::Instant::now();
            while start.elapsed() < Duration::from_secs(secs) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let mut buf = [0u8; 4];
                        let _ = stream.read(&mut buf);
                    }
                    Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(20));
                    }
                    Err(_) => break,
                }
            }
        }
        "hold-lock" => {
            let lock_path = std::path::PathBuf::from(args.get(2).expect("lock path"));
            let ready_path = std::path::PathBuf::from(args.get(3).expect("ready path"));
            let secs: u64 = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(30);
            let guard = eui_process::FileLock::acquire(&lock_path)
                .unwrap()
                .expect("child acquires lock");
            std::fs::write(&ready_path, b"ready").unwrap();
            std::thread::sleep(Duration::from_secs(secs));
            drop(guard);
        }
        "exit-now" => {
            std::process::exit(0);
        }
        _ => {
            eprintln!("unknown fake-proc mode: {mode}");
            std::process::exit(2);
        }
    }
}
