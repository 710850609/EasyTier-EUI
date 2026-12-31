//! 下载响应：mime 映射 + RFC5987 文件名（对齐 `dispatcher.HttpResponse.fill_headers`）。

/// 按扩展名映射 Content-Type。
pub fn mime_for(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" => "application/javascript; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    }
}

/// RFC 5987：非 ASCII 文件名追加 `filename*=UTF-8''...`，ASCII 用 `filename="..."`。
pub fn content_disposition(filename: &str) -> String {
    if filename.is_ascii() {
        return format!("attachment; filename=\"{filename}\"");
    }
    let encoded = rfc5987_encode(filename);
    let ascii_name: String = filename
        .chars()
        .filter(|c| c.is_ascii())
        .collect::<String>()
        .replace('"', "");
    format!("attachment; filename=\"{ascii_name}\"; filename*=UTF-8''{encoded}")
}

/// 保留 `A-Za-z0-9._-~`，其余字节百分号编码（对齐 `urllib.parse.quote(s, safe='')`）。
fn rfc5987_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'.' | b'-' | b'_' | b'~' => {
                out.push(*b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mime_mapping() {
        assert_eq!(mime_for("a.js"), "application/javascript; charset=utf-8");
        assert_eq!(mime_for("a.html"), "text/html; charset=utf-8");
        assert_eq!(mime_for("a.unknown"), "application/octet-stream");
    }

    #[test]
    fn disposition_ascii() {
        assert_eq!(
            content_disposition("easytier.zip"),
            "attachment; filename=\"easytier.zip\""
        );
    }

    #[test]
    fn disposition_non_ascii() {
        // 中文文件名：ASCII 部分回退 + RFC5987 filename*
        let d = content_disposition("节点.txt");
        assert!(d.contains("filename*=UTF-8''"), "actual: {d}");
        assert!(d.contains("%E8%8A%82")); // 节 的 UTF-8 百分号编码
    }
}
