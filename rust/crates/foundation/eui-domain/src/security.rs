//! 文件名 / profile 安全校验（对齐现有 `backend/utils/security.py`）。

use crate::CoreError;

/// 危险字符/序列（路径分隔、命令分隔、重定向、命令替换、换行）。
const DANGEROUS: &[&str] = &["/", "\\", ";", "&", "|", "`", "$(", ">", "<"];

/// 校验文件名：非空、无危险字符、无换行。失败返回 `CoreError::ProfileInvalid`。
pub fn sanitize_filename(name: &str) -> Result<(), CoreError> {
    if name.is_empty() {
        return Err(CoreError::ProfileInvalid("empty filename".into()));
    }
    if name.contains('\r') || name.contains('\n') {
        tracing::warn!("文件名包含换行符等危险字符，已拒绝: {name:?}");
        return Err(CoreError::ProfileInvalid(
            "filename contains newline".into(),
        ));
    }
    for pat in DANGEROUS {
        if name.contains(pat) {
            tracing::warn!("文件名包含危险字符模式 '{pat}'，已拒绝: {name:?}");
            return Err(CoreError::ProfileInvalid(format!(
                "dangerous pattern: {pat}"
            )));
        }
    }
    Ok(())
}

/// 校验 profile 名并保证 `.toml` 后缀（对齐 `validate_profile`）。
pub fn validate_profile(profile: &str) -> Result<String, CoreError> {
    sanitize_filename(profile)?;
    if profile.ends_with(".toml") {
        Ok(profile.to_string())
    } else {
        Ok(format!("{profile}.toml"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appends_toml_suffix() {
        assert_eq!(validate_profile("linbo-1").unwrap(), "linbo-1.toml");
        assert_eq!(validate_profile("a.toml").unwrap(), "a.toml");
    }

    #[test]
    fn rejects_dangerous() {
        assert!(validate_profile("a/b").is_err());
        assert!(validate_profile("a;b").is_err());
        assert!(validate_profile("../etc").is_err());
        assert!(validate_profile("").is_err());
        assert!(validate_profile("a\r\nb").is_err());
    }
}
