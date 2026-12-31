//! 空闲端口分配（对齐 `et_util.get_available_port`，区间内随机起点环形扫描以降低并发惊群碰撞）。

use std::io;
use std::net::TcpListener;

use rand::Rng;

pub fn get_available_port(start: u16, end: u16) -> io::Result<u16> {
    if start > end {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("invalid port range {start}-{end}"),
        ));
    }
    let span = (end as u32 - start as u32) + 1;
    let offset = if span <= 1 {
        0
    } else {
        rand::thread_rng().gen_range(0..span)
    };
    for i in 0..span {
        let p = start as u32 + ((offset + i) % span);
        let port = p as u16;
        // 绑定 0.0.0.0 探测；成功后立即释放（探测语义）。
        if TcpListener::bind(("0.0.0.0", port)).is_ok() {
            return Ok(port);
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AddrInUse,
        format!("no available port in {start}-{end}"),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allocates_free_port() {
        let p = get_available_port(16888, 65535).unwrap();
        assert!((16888..=65535).contains(&p));
    }

    #[test]
    fn skips_bound_port() {
        // 占住一个端口，扫描固定小区间应跳过被占用端口。
        let held = TcpListener::bind(("0.0.0.0", 0)).unwrap();
        let held_port = held.local_addr().unwrap().port();
        let lo = held_port.saturating_sub(4);
        let hi = held_port.saturating_add(4);
        let p = get_available_port(lo, hi).unwrap();
        assert_ne!(p, held_port);
    }
}
