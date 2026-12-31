//! 静态资源解析 + 缓存头（对齐 `dispatcher` 的静态回退）。

use std::path::{Path, PathBuf};

/// 静态资源来源：磁盘目录或编译期内嵌表。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrontendSource {
    Disk(PathBuf),
    Embedded,
}

/// 解析 `frontend_dir` 下静态资源，返回存在的文件路径。
pub fn resolve_static(frontend_dir: &Path, resource: &str) -> Option<PathBuf> {
    if resource.contains("..") {
        return None;
    }
    let path = frontend_dir.join(resource);
    let canonical = path.canonicalize().ok()?;
    let root = frontend_dir.canonicalize().ok()?;
    if !canonical.starts_with(&root) || !canonical.is_file() {
        return None;
    }
    Some(canonical)
}

/// 内嵌表是否包含资源（编译期生成）。
#[cfg(feature = "embed-frontend")]
mod embedded {
    include!(concat!(env!("OUT_DIR"), "/embedded_frontend.rs"));

    fn normalize_embedded_resource(resource: &str) -> Option<&str> {
        if resource.is_empty()
            || resource.starts_with('/')
            || resource.contains("..")
            || resource.contains('\\')
        {
            return None;
        }
        Some(resource)
    }

    #[allow(clippy::absurd_extreme_comparisons)]
    pub fn available() -> bool {
        // Dev/test builds without frontend/dist generate a zero-length table.
        EMBEDDED_FRONTEND_FILE_COUNT > 0
    }

    pub fn count() -> usize {
        EMBEDDED_FRONTEND_FILE_COUNT
    }

    pub fn resolve(resource: &str) -> Option<&'static [u8]> {
        let resource = normalize_embedded_resource(resource)?;
        lookup(resource)
    }
}

#[cfg(not(feature = "embed-frontend"))]
mod embedded {
    pub fn available() -> bool {
        false
    }

    pub fn count() -> usize {
        0
    }

    pub fn resolve(_resource: &str) -> Option<&'static [u8]> {
        None
    }
}

/// 当前二进制是否带非空内嵌前端表。
pub fn embedded_available() -> bool {
    embedded::available()
}

/// 内嵌前端文件数量。
pub fn embedded_file_count() -> usize {
    embedded::count()
}

/// 解析内嵌静态资源（拒绝 `..`/反斜杠/绝对路径）。
pub fn resolve_embedded(resource: &str) -> Option<&'static [u8]> {
    embedded::resolve(resource)
}

/// 缓存策略：hash 资源 long-cache，html no-cache，其余无缓存头（返回 None）。
pub fn cache_header(resource: &str) -> Option<&'static str> {
    let ext = resource.rsplit('.').next().unwrap_or("");
    match ext {
        "html" => Some("no-cache"),
        "js" | "css" | "png" | "jpg" | "jpeg" | "gif" | "svg" | "ico" | "webp" | "woff"
        | "woff2" => Some("public, max-age=31536000, immutable"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_policy() {
        assert_eq!(cache_header("index.html"), Some("no-cache"));
        assert_eq!(
            cache_header("assets/index-BFqU6y5k.js"),
            Some("public, max-age=31536000, immutable")
        );
        assert_eq!(
            cache_header("assets/style.css"),
            Some("public, max-age=31536000, immutable")
        );
        assert_eq!(
            cache_header("favicon.ico"),
            Some("public, max-age=31536000, immutable")
        );
        assert_eq!(cache_header("app.js.map"), None); // 非 html/长缓存扩展名
    }

    #[test]
    fn embedded_lookup_rejects_traversal_and_backslash() {
        assert_eq!(resolve_embedded("../index.html"), None);
        assert_eq!(resolve_embedded("assets\\index.js"), None);
        assert_eq!(resolve_embedded("/index.html"), None);
        assert_eq!(resolve_embedded(""), None);
        assert_eq!(resolve_embedded("definitely-not-exists.js"), None);
    }

    #[cfg(feature = "embed-frontend")]
    #[test]
    fn embedded_frontend_index_is_available_when_dist_built() {
        if !embedded_available() {
            eprintln!("skip: frontend/dist 未构建，内嵌表为空");
            return;
        }
        assert!(embedded_file_count() >= 1);
        let index = resolve_embedded("index.html").expect("内嵌表应包含 index.html");
        assert!(!index.is_empty());
    }
}
