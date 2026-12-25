//! 本地化消息查找（对齐 `backend/locales/__init__.py` 的 `get_message`）。

use eui_http::Lang;

/// 查找消息并做 `{name}` 插值；key 不存在时返回 key 本身，存在空串文案时返回空串。
pub fn message(lang: Lang, key: &str, args: &[(&str, &str)]) -> String {
    let Some(texts) = crate::messages_data::texts(key) else {
        return key.to_string();
    };
    let idx = match lang {
        Lang::ZhCn => 0,
        Lang::ZhTw => 1,
        Lang::EnUs => 2,
        Lang::DeDe => 3,
        Lang::FrFr => 4,
    };
    let template = texts[idx];
    let mut out = template.to_string();
    for (name, value) in args {
        out = out.replace(&format!("{{{name}}}"), value);
    }
    out
}
