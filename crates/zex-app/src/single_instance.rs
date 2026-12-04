//! 单实例：用本机 loopback 端口做互斥与路径转发。
//!
//! 首个实例绑定 `127.0.0.1:47823` 并监听；第二个实例连接该端口写入 UTF-8
//! 路径后退出。端口已被占用即视为已有实例，无需管理员权限，也不写注册表。

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::time::Duration;

use crate::double_click::is_supported_archive;

/// 默认监听端口。
pub const DEFAULT_PORT: u16 = 47_823;

/// 第二实例「只把已有窗口带到前台」时发送的哨兵。
///
/// 正常转发的内容是文件路径，不可能以 `\u{1}` 开头。
pub const SHOW_SENTINEL: &str = "\u{1}";

/// 首个实例持有的监听线程。
pub struct SingleInstance {
    pub port: u16,
    _thread: std::thread::JoinHandle<()>,
}

/// 尝试成为首个实例。
///
/// `Ok(Some(_))` 表示已绑定端口；`Ok(None)` 表示端口已被占用（已有实例）。
pub fn acquire(
    on_open: impl Fn(String) + Send + 'static,
) -> std::io::Result<Option<SingleInstance>> {
    acquire_on(DEFAULT_PORT, on_open)
}

/// 在指定端口尝试成为首个实例；`port = 0` 由系统分配。
pub fn acquire_on(
    port: u16,
    on_open: impl Fn(String) + Send + 'static,
) -> std::io::Result<Option<SingleInstance>> {
    let listener = match TcpListener::bind(("127.0.0.1", port)) {
        Ok(listener) => listener,
        Err(error) if error.kind() == std::io::ErrorKind::AddrInUse => return Ok(None),
        Err(error) => return Err(error),
    };
    let port = listener.local_addr()?.port();

    let thread = std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else {
                continue;
            };
            let mut text = String::new();
            let _ = stream.read_to_string(&mut text);
            if !text.is_empty() {
                on_open(text);
            }
        }
    });

    Ok(Some(SingleInstance {
        port,
        _thread: thread,
    }))
}

/// 把路径转发给已运行实例。
pub fn forward(path: &str) -> std::io::Result<()> {
    forward_to(DEFAULT_PORT, path)
}

/// 把路径转发到指定端口。
pub fn forward_to(port: u16, path: &str) -> std::io::Result<()> {
    let address = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let mut stream = TcpStream::connect_timeout(&address, Duration::from_secs(2))?;
    stream.write_all(path.as_bytes())?;
    stream.flush()
}

/// 请求已运行实例把窗口带到前台。
pub fn forward_show() -> std::io::Result<()> {
    forward_show_to(DEFAULT_PORT)
}

/// 请求指定端口的实例把窗口带到前台。
pub fn forward_show_to(port: u16) -> std::io::Result<()> {
    forward_to(port, SHOW_SENTINEL)
}

/// 从命令行参数里挑第一个「存在且受支持」的归档。
pub fn archive_from_args(args: impl Iterator<Item = String>) -> Option<String> {
    for arg in args {
        if arg.starts_with('-') {
            continue;
        }
        let path = Path::new(&arg);
        if path.is_file() && is_supported_archive(path) {
            return Some(arg);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_instance_forwards_a_chinese_path() {
        let (tx, rx) = std::sync::mpsc::channel();
        let first = acquire_on(0, move |path| {
            let _ = tx.send(path);
        })
        .unwrap()
        .expect("the first instance should acquire the port");

        forward_to(first.port, r"C:\归档\示例.zip").unwrap();

        assert_eq!(
            rx.recv_timeout(Duration::from_secs(3)).unwrap(),
            r"C:\归档\示例.zip"
        );
    }

    #[test]
    fn a_second_acquire_reports_an_existing_instance() {
        let first = acquire_on(0, |_| {})
            .unwrap()
            .expect("the first instance should acquire the port");

        let second = acquire_on(first.port, |_| {}).unwrap();

        assert!(second.is_none());
    }

    #[test]
    fn show_request_reaches_the_first_instance() {
        let (tx, rx) = std::sync::mpsc::channel();
        let first = acquire_on(0, move |message| {
            let _ = tx.send(message);
        })
        .unwrap()
        .expect("the first instance should acquire the port");

        forward_show_to(first.port).unwrap();

        assert_eq!(
            rx.recv_timeout(Duration::from_secs(3)).unwrap(),
            SHOW_SENTINEL
        );
    }

    #[test]
    fn archive_from_args_skips_flags_and_missing_files() {
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("real.zip");
        std::fs::write(&real, b"x").unwrap();
        let missing = dir.path().join("missing.zip");

        let args = vec![
            "--help".to_owned(),
            missing.display().to_string(),
            real.display().to_string(),
        ];

        assert_eq!(
            archive_from_args(args.into_iter()),
            Some(real.display().to_string())
        );
    }
}
