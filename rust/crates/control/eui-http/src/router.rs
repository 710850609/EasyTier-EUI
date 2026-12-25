//! 路由：`<module>/<function>` 派发 + base_uri + 静态回退（对齐 `dispatcher.get_request`）。

use eui_domain::CoreError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RouteTarget {
    Api {
        module: String,
        function: String,
    },
    Static {
        resource: String,
    },
    /// 请求未以 base_uri 开头，302 重定向。
    Redirect {
        location: String,
    },
}

/// 解析请求路径 → API 派发 / 静态资源 / 重定向。
///
/// 对齐 `dispatcher`：三段且首段 `api` 为 API；否则回退静态（空 → `index.html`，`..` 拒绝）。
pub fn parse_path(path: &str, base_uri: &str) -> Result<RouteTarget, CoreError> {
    if !path.starts_with(base_uri) {
        return Ok(RouteTarget::Redirect {
            location: base_uri.to_string(),
        });
    }
    let rest = if base_uri == "/" {
        path.to_string()
    } else {
        path.replacen(base_uri, "", 1)
    };
    let rest = rest.split('?').next().unwrap_or("");

    // split('/') 首元素为前导 '/' 的空段，丢弃之（对齐 Python `[1:]`）。
    let parts: Vec<&str> = rest.split('/').collect();
    let segments: Vec<&str> = if parts.len() > 1 {
        parts[1..].to_vec()
    } else {
        Vec::new()
    };

    if segments.len() == 3 && segments[0] == "api" {
        return Ok(RouteTarget::Api {
            module: segments[1].to_string(),
            function: segments[2].to_string(),
        });
    }

    let resource = if segments.is_empty() || (segments.len() == 1 && segments[0].is_empty()) {
        "index.html".to_string()
    } else {
        segments.join("/")
    };
    if resource.contains("..") {
        return Err(CoreError::PathTraversal);
    }
    Ok(RouteTarget::Static { resource })
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = "/cgi/ThirdParty/EasyTier-EUI/index.cgi";

    #[test]
    fn api_dispatch() {
        assert_eq!(
            parse_path(&format!("{BASE}/api/monitor/list"), BASE).unwrap(),
            RouteTarget::Api {
                module: "monitor".into(),
                function: "list".into()
            }
        );
    }

    #[test]
    fn static_fallback() {
        assert_eq!(
            parse_path(&format!("{BASE}/"), BASE).unwrap(),
            RouteTarget::Static {
                resource: "index.html".into()
            }
        );
        assert_eq!(
            parse_path(&format!("{BASE}/assets/index.js"), BASE).unwrap(),
            RouteTarget::Static {
                resource: "assets/index.js".into()
            }
        );
    }

    #[test]
    fn redirect_on_base_mismatch() {
        assert_eq!(
            parse_path("/other/path", BASE).unwrap(),
            RouteTarget::Redirect {
                location: BASE.to_string()
            }
        );
    }

    #[test]
    fn rejects_traversal() {
        assert!(parse_path(&format!("{BASE}/../etc/passwd"), BASE).is_err());
    }
}
