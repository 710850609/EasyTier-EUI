//! 访问地址格式化与终端二维码渲染（`eui serve` / `eui-desktop` 共用）。

use std::net::{IpAddr, SocketAddr};

use qrcode::{Color, QrCode};

/// 根据实际监听地址生成可访问 URL 列表。
///
/// - 监听 `0.0.0.0` / `::` 时：优先返回各 LAN IPv4 地址，最后附带本机回环地址；
/// - 监听具体地址时：只返回该地址对应的 URL；
/// - 第 1 个地址用于终端二维码，方便移动设备扫描。
pub fn access_urls(bind_addr: SocketAddr, base_uri: &str, https: bool) -> Vec<String> {
    let lan_hosts: Vec<String> = crate::net::lan_ips()
        .into_iter()
        .filter_map(|item| item.ip.parse::<IpAddr>().ok())
        .filter(|ip| crate::net::is_routable_lan_ip(*ip))
        .map(|ip| ip.to_string())
        .collect();
    access_urls_with_lan(bind_addr, base_uri, https, &lan_hosts)
}

fn access_urls_with_lan(
    bind_addr: SocketAddr,
    base_uri: &str,
    https: bool,
    lan_hosts: &[String],
) -> Vec<String> {
    let scheme = if https { "https" } else { "http" };
    let port = bind_addr.port();
    if bind_addr.ip().is_unspecified() {
        let mut urls: Vec<String> = Vec::new();
        for host in lan_hosts {
            let url = build_url(scheme, host, port, base_uri);
            if !urls.contains(&url) {
                urls.push(url);
            }
        }
        let local_host = if bind_addr.is_ipv6() {
            "[::1]".to_string()
        } else {
            "127.0.0.1".to_string()
        };
        let local_url = build_url(scheme, &local_host, port, base_uri);
        if !urls.contains(&local_url) {
            urls.push(local_url);
        }
        return urls;
    }
    let host = match bind_addr.ip() {
        IpAddr::V4(v4) => v4.to_string(),
        IpAddr::V6(v6) => format!("[{v6}]"),
    };
    vec![build_url(scheme, &host, port, base_uri)]
}

fn build_url(scheme: &str, host: &str, port: u16, base_uri: &str) -> String {
    format!("{scheme}://{host}:{port}{base_uri}")
}

/// 渲染带明显黑白对比的终端二维码（ANSI 24-bit + Unicode 半块字符）。
pub fn render_terminal_qr(text: &str) -> Result<String, String> {
    let code = QrCode::new(text.as_bytes()).map_err(|e| format!("二维码生成失败: {e}"))?;
    let width = code.width();
    let colors = code.to_colors();
    let quiet_zone = 4usize;
    let total = width + quiet_zone * 2;
    let module = |x: usize, y: usize| -> bool {
        let qz = quiet_zone;
        if x < qz || y < qz {
            return false;
        }
        let mx = x - qz;
        let my = y - qz;
        if mx >= width || my >= width {
            return false;
        }
        colors[my * width + mx] != Color::Light
    };

    const TOP_DARK_BOTTOM_DARK: &str = "\x1b[38;2;0;0;0m\x1b[48;2;0;0;0m▀";
    const TOP_DARK_BOTTOM_LIGHT: &str = "\x1b[38;2;0;0;0m\x1b[48;2;255;255;255m▀";
    const TOP_LIGHT_BOTTOM_DARK: &str = "\x1b[38;2;255;255;255m\x1b[48;2;0;0;0m▀";
    const TOP_LIGHT_BOTTOM_LIGHT: &str = "\x1b[38;2;255;255;255m\x1b[48;2;255;255;255m▀";

    let mut out = String::new();
    let mut y = 0usize;
    while y < total {
        for x in 0..total {
            let top_dark = module(x, y);
            let bottom_dark = if y + 1 < total {
                module(x, y + 1)
            } else {
                false
            };
            out.push_str(match (top_dark, bottom_dark) {
                (true, true) => TOP_DARK_BOTTOM_DARK,
                (true, false) => TOP_DARK_BOTTOM_LIGHT,
                (false, true) => TOP_LIGHT_BOTTOM_DARK,
                (false, false) => TOP_LIGHT_BOTTOM_LIGHT,
            });
        }
        out.push_str("\x1b[0m\n");
        y += 2;
    }
    Ok(out)
}

/// 格式化为终端日志输出：访问地址列表 + 第 1 个地址的二维码。
pub fn format_access_info(urls: &[String]) -> String {
    if urls.is_empty() {
        return String::new();
    }
    let mut out = String::new();
    out.push_str("访问地址:\n");
    for (index, url) in urls.iter().enumerate() {
        out.push_str(&format!("  {}. {}\n", index + 1, url));
    }
    if urls.iter().all(|url| {
        url.contains("://127.0.0.1:") || url.contains("://localhost:") || url.contains("://[::1]:")
    }) {
        out.push_str(
            "提示: 当前仅监听本机回环地址，移动设备无法访问；如需局域网扫描，请将监听地址设为 0.0.0.0。\n",
        );
    }
    out.push_str("移动设备扫码访问（使用第 1 个地址）:\n");
    match render_terminal_qr(&urls[0]) {
        Ok(qr) => out.push_str(&qr),
        Err(err) => out.push_str(&format!("{err}\n")),
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{Ipv4Addr, Ipv6Addr};

    #[test]
    fn urls_for_loopback_bind() {
        let bind = SocketAddr::from((Ipv4Addr::LOCALHOST, 5666));
        let urls = access_urls_with_lan(bind, "/cgi/ThirdParty/EasyTier-EUI/index.cgi", false, &[]);
        assert_eq!(
            urls,
            vec!["http://127.0.0.1:5666/cgi/ThirdParty/EasyTier-EUI/index.cgi"]
        );
    }

    #[test]
    fn urls_for_unspecified_bind_prefer_lan() {
        let bind = SocketAddr::from((Ipv4Addr::UNSPECIFIED, 5666));
        let urls = access_urls_with_lan(
            bind,
            "/cgi/ThirdParty/EasyTier-EUI/index.cgi",
            false,
            &["192.168.1.10".to_string(), "10.0.0.2".to_string()],
        );
        assert_eq!(
            urls[0],
            "http://192.168.1.10:5666/cgi/ThirdParty/EasyTier-EUI/index.cgi"
        );
        assert_eq!(
            urls[1],
            "http://10.0.0.2:5666/cgi/ThirdParty/EasyTier-EUI/index.cgi"
        );
        assert_eq!(
            urls[2],
            "http://127.0.0.1:5666/cgi/ThirdParty/EasyTier-EUI/index.cgi"
        );
    }

    #[test]
    fn urls_for_specific_ipv6_bind() {
        let bind = SocketAddr::from((Ipv6Addr::LOCALHOST, 8080));
        let urls = access_urls_with_lan(bind, "/", true, &[]);
        assert_eq!(urls, vec!["https://[::1]:8080/"]);
    }

    #[test]
    fn formats_access_info_with_qr() {
        let urls = vec!["http://127.0.0.1:5666/cgi/ThirdParty/EasyTier-EUI/index.cgi".to_string()];
        let info = format_access_info(&urls);
        assert!(info.contains("访问地址:"));
        assert!(info.contains(&urls[0]));
        assert!(info.contains("仅监听本机回环地址"));
        assert!(info.contains('▀'));
    }

    #[test]
    fn renders_terminal_qr_with_ansi_reset() {
        let qr = render_terminal_qr("http://127.0.0.1:5666/").expect("qr");
        assert!(qr.contains('▀'));
        assert!(qr.contains("\x1b[0m\n"));
    }
}
