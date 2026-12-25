//! 统一响应模型（对齐 `dispatcher.HttpResponse`）。

use std::borrow::Cow;
use std::collections::HashMap;
use std::path::PathBuf;

/// 文件响应附加信息（对齐 `HttpResponse.file` + `download_name` + 缓存策略）。
#[derive(Debug, Clone, Default)]
pub struct FileBody {
    pub path: PathBuf,
    /// 存在时追加 `Content-Disposition: attachment`（RFC5987）。
    pub download_name: Option<String>,
    /// 显式 MIME（缺省按扩展名映射）。
    pub mime_type: Option<String>,
    /// 静态资源缓存策略（html no-cache / 带 hash 资源 immutable）。
    pub cache_control: Option<String>,
}

/// 内存/内嵌字节响应（前端内嵌资源与测试）。
#[derive(Debug, Clone)]
pub struct BytesBody {
    pub data: Cow<'static, [u8]>,
    pub download_name: Option<String>,
    pub mime_type: Option<String>,
    pub cache_control: Option<String>,
}

#[derive(Debug, Default)]
pub enum Body {
    #[default]
    Empty,
    Json(serde_json::Value),
    File(FileBody),
    Bytes(BytesBody),
}

#[derive(Debug, Default)]
pub struct Response {
    pub status: u16,
    pub headers: HashMap<String, String>,
    pub body: Body,
}

impl Response {
    pub fn json(code: i32, data: serde_json::Value) -> Self {
        Self {
            status: 200,
            headers: HashMap::new(),
            body: Body::Json(serde_json::json!({ "code": code, "data": data })),
        }
    }

    pub fn redirect(location: impl Into<String>, message: String) -> Self {
        let mut headers = HashMap::new();
        headers.insert("Location".to_string(), location.into());
        Self {
            status: 302,
            headers,
            body: Body::Json(serde_json::json!({ "code": 1, "data": message })),
        }
    }

    pub fn file(
        path: PathBuf,
        download_name: Option<String>,
        cache_control: Option<String>,
    ) -> Self {
        Self {
            status: 200,
            headers: HashMap::new(),
            body: Body::File(FileBody {
                path,
                download_name,
                mime_type: None,
                cache_control,
            }),
        }
    }

    /// 下载响应：显式 MIME + 附件文件名。
    pub fn download(
        path: PathBuf,
        download_name: impl Into<String>,
        mime_type: impl Into<String>,
    ) -> Self {
        Self {
            status: 200,
            headers: HashMap::new(),
            body: Body::File(FileBody {
                path,
                download_name: Some(download_name.into()),
                mime_type: Some(mime_type.into()),
                cache_control: None,
            }),
        }
    }

    /// 字节响应（内嵌静态资源等）。
    pub fn bytes(
        data: impl Into<Cow<'static, [u8]>>,
        mime_type: impl Into<String>,
        cache_control: Option<String>,
    ) -> Self {
        Self {
            status: 200,
            headers: HashMap::new(),
            body: Body::Bytes(BytesBody {
                data: data.into(),
                download_name: None,
                mime_type: Some(mime_type.into()),
                cache_control,
            }),
        }
    }

    pub fn empty(status: u16) -> Self {
        Self {
            status,
            headers: HashMap::new(),
            body: Body::Empty,
        }
    }
}
