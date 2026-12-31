//! 实例 ID（对应配置 profile），带路径安全校验。

use std::str::FromStr;

use crate::security::validate_profile;
use crate::CoreError;

/// 一个组网实例的唯一标识，与 `config/<profile>.toml` 一一对应。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct InstanceId(String);

impl InstanceId {
    /// 从 profile 名构造（自动补齐 `.toml`、做安全校验）。
    pub fn from_profile(profile: &str) -> Result<Self, CoreError> {
        Ok(Self(validate_profile(profile)?))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// 返回带 `.toml` 后缀的 profile 名（作为配置文件名 / `et_run.json` 的 key）。
    pub fn profile(&self) -> &str {
        &self.0
    }
}

impl FromStr for InstanceId {
    type Err = CoreError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::from_profile(s)
    }
}

impl std::fmt::Display for InstanceId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
