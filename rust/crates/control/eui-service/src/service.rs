//! 实例服务（对齐 `actions/services.py`）：启停 / 状态 / 重启 / 自启 / 节点查询 / 日志。

use std::collections::BTreeSet;

use eui_config::Layout;
use eui_domain::{CoreError, InstanceId};
use eui_et::adapter::ServiceStatus;
use eui_et::models::{LogLevel, LogPage, LogQuery, PeerQuery, PeerView};
use eui_et::EtFacade;

use crate::et_run_info;

/// 启动/重启结果（对齐 `__start_with_rollback` 返回结构）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartOutcome {
    pub success: bool,
    pub rollback: bool,
    pub error: String,
}

pub struct InstanceService<'a> {
    layout: &'a Layout,
    facade: &'a EtFacade,
}

impl<'a> InstanceService<'a> {
    pub fn new(layout: &'a Layout, facade: &'a EtFacade) -> Self {
        Self { layout, facade }
    }

    pub fn layout(&self) -> &Layout {
        self.layout
    }

    /// 列出所有实例（config 目录下的 `.toml`）。
    pub fn list_instances(&self) -> Result<Vec<InstanceId>, CoreError> {
        let dir = self.layout.config_dir();
        if !dir.exists() {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        for entry in std::fs::read_dir(&dir)? {
            let name = entry?.file_name().to_string_lossy().to_string();
            if name.to_lowercase().ends_with(".toml") {
                if let Ok(id) = InstanceId::from_profile(&name) {
                    out.push(id);
                }
            }
        }
        out.sort_by(|a, b| a.profile().cmp(b.profile()));
        Ok(out)
    }

    fn has_config_files(&self) -> bool {
        let dir = self.layout.config_dir();
        let Ok(entries) = std::fs::read_dir(&dir) else {
            return false;
        };
        entries.flatten().any(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .to_lowercase()
                .ends_with(".toml")
        })
    }

    /// 当前运行中的 profile 集合（供 OpenWrt 集成 reconcile 使用）。
    pub fn running_profiles(&self) -> BTreeSet<String> {
        let Ok(ids) = self.list_instances() else {
            return BTreeSet::new();
        };
        ids.into_iter()
            .filter(|id| self.status_by_profile(id.profile()))
            .map(|id| id.profile().to_string())
            .collect()
    }

    /// 启动实例（对齐 `services.start`：配置文件不存在时报错）。
    pub fn start(&self, instance: &InstanceId) -> Result<(), CoreError> {
        let toml = self.layout.et_config_file(instance.profile());
        if !toml.exists() {
            return Err(CoreError::ProfileNotFound(instance.profile().to_string()));
        }
        crate::openwrt::prepare_for_profile_start(self.layout, instance.profile());
        if let Err(e) = self.facade.start_network(&toml, instance) {
            tracing::error!(
                "启动 EasyTier 配置失败: profile={}: {e}",
                instance.profile()
            );
            return Err(e);
        }
        Ok(())
    }

    pub fn stop(&self, instance: &InstanceId) -> Result<(), CoreError> {
        self.facade.stop_network(instance)
    }

    pub fn status(&self, instance: &InstanceId) -> Result<bool, CoreError> {
        self.facade.status(instance)
    }

    /// 按 profile 名查询运行状态；解析失败或查询异常按未运行处理（对齐 `services.status`）。
    pub fn status_by_profile(&self, profile: &str) -> bool {
        match InstanceId::from_profile(profile) {
            Ok(id) => match self.facade.status(&id) {
                Ok(running) => running,
                Err(e) => {
                    tracing::warn!("[list_config_status] status check failed for {profile}: {e}");
                    false
                }
            },
            Err(e) => {
                tracing::warn!("[list_config_status] status check failed for {profile}: {e}");
                false
            }
        }
    }

    pub fn restart(&self, instance: &InstanceId) -> Result<(), CoreError> {
        self.stop(instance)?;
        self.start(instance)
    }

    /// 尝试启动配置（对齐 `__start_with_rollback.try_start`）：返回 `(是否运行中, 错误信息)`。
    fn try_start_profile(&self, profile: &str, config_not_found_msg: &str) -> (bool, String) {
        let Ok(id) = InstanceId::from_profile(profile) else {
            return (
                false,
                CoreError::ProfileInvalid(profile.to_string()).to_string(),
            );
        };
        let toml = self.layout.et_config_file(id.profile());
        if !toml.exists() {
            return (false, config_not_found_msg.to_string());
        }
        crate::openwrt::prepare_for_profile_start(self.layout, id.profile());
        match self.facade.start_network(&toml, &id) {
            Ok(()) => (self.status_by_profile(id.profile()), String::new()),
            Err(e) => (false, e.to_string()),
        }
    }

    /// 对齐 `services.__start_with_rollback`：启动失败且允许回滚时用 `.rollback` 恢复后重试。
    pub fn start_with_rollback(
        &self,
        profile: &str,
        config_not_found_msg: &str,
        rollback: bool,
    ) -> StartOutcome {
        let (ok, error) = self.try_start_profile(profile, config_not_found_msg);
        if ok {
            return StartOutcome {
                success: true,
                rollback: false,
                error: String::new(),
            };
        }
        let error = if error.is_empty() {
            "start_failed".to_string()
        } else {
            error
        };
        if !rollback {
            tracing::warn!("启动【{profile}】失败，且无备份配置可回滚: {error}");
            return StartOutcome {
                success: false,
                rollback: false,
                error,
            };
        }
        let Ok(id) = InstanceId::from_profile(profile) else {
            return StartOutcome {
                success: false,
                rollback: false,
                error,
            };
        };
        let config_file = self.layout.et_config_file(id.profile());
        let rollback_file = crate::config::rollback_path(&config_file);
        if !rollback_file.exists() {
            tracing::warn!("启动【{profile}】失败，且无备份配置可回滚: {error}");
            return StartOutcome {
                success: false,
                rollback: false,
                error,
            };
        }
        tracing::warn!("启动【{profile}】失败，使用备份配置回滚重启...");
        let _ = std::fs::copy(&rollback_file, &config_file);
        let (ok, rollback_error) = self.try_start_profile(profile, config_not_found_msg);
        if ok {
            tracing::info!("启动【{profile}】失败后使用备份配置回滚成功");
        } else {
            tracing::error!("启动【{profile}】回滚重启仍失败: {rollback_error}");
        }
        StartOutcome {
            success: ok,
            rollback: true,
            error: if ok { error } else { rollback_error },
        }
    }

    /// 对齐 `services.restart`：运行中先停止并轮询等待，再带备份回滚启动。
    pub fn restart_with_rollback(&self, profile: &str, config_not_found_msg: &str) -> StartOutcome {
        tracing::info!("重启 ET 服务: profile={profile}");
        let is_running = self.status_by_profile(profile);
        if is_running {
            if let Ok(id) = InstanceId::from_profile(profile) {
                let _ = self.stop(&id);
            }
            let mut retries = 20;
            while retries > 0 && self.status_by_profile(profile) {
                std::thread::sleep(std::time::Duration::from_millis(500));
                retries -= 1;
            }
            if self.status_by_profile(profile) {
                tracing::warn!("等待服务停止超时，仍尝试启动: profile={profile}");
            }
        }
        self.start_with_rollback(profile, config_not_found_msg, is_running)
    }

    pub fn get_peers(
        &self,
        instance: &InstanceId,
        opts: PeerQuery,
    ) -> Result<Vec<PeerView>, CoreError> {
        self.facade.get_peers(instance, opts)
    }

    pub fn get_logs(&self, query: LogQuery) -> Result<LogPage, CoreError> {
        self.facade.get_logs(query)
    }

    /// 对齐 `services.start_all`：按 `et_run.json` 的自启与系统服务标记启动。
    pub fn start_all(&self) -> Result<Vec<String>, CoreError> {
        if !self.has_config_files() {
            tracing::info!("暂无配置文件，跳过启动服务");
            return Ok(Vec::new());
        }
        let infos = et_run_info::get_all(self.layout);
        let multi = self.facade.supports_multi_instance();
        let mut system_profiles: Vec<String> = Vec::new();
        let mut started: Vec<String> = Vec::new();
        for info in infos.values() {
            if info.use_system_service {
                system_profiles.push(info.profile.clone());
            } else if info.autostart {
                if self.status_by_profile(&info.profile) {
                    tracing::info!("配置已在运行，跳过: {}", info.profile);
                    started.push(info.profile.clone());
                    continue;
                }
                if multi || started.is_empty() {
                    if let Ok(id) = InstanceId::from_profile(&info.profile) {
                        tracing::info!("启动 EasyTier 配置: {}", info.profile);
                        match self.start(&id) {
                            Ok(()) => started.push(info.profile.clone()),
                            Err(e) => {
                                tracing::warn!("启动 EasyTier 配置【{}】失败: {e}", info.profile)
                            }
                        }
                    }
                }
            }
        }
        if !system_profiles.is_empty() {
            tracing::info!("启动 EasyTier 系统注册服务: {system_profiles:?}");
        }
        if let Some(first) = system_profiles.first() {
            if let Ok(id) = InstanceId::from_profile(first) {
                if let Err(e) = self.start(&id) {
                    tracing::error!("启动系统服务失败: profile={first}: {e}");
                }
            }
        }
        Ok(started)
    }

    /// 对齐 `services.stop_all`：停止运行中的实例，系统服务最后停止。
    pub fn stop_all(&self) -> Result<Vec<String>, CoreError> {
        let infos = et_run_info::get_all(self.layout);
        let mut stop_profiles: Vec<String> = Vec::new();
        let mut system_profile: Option<String> = None;
        for info in infos.values() {
            if self.status_by_profile(&info.profile) {
                if info.use_system_service {
                    system_profile = Some(info.profile.clone());
                } else if let Ok(id) = InstanceId::from_profile(&info.profile) {
                    tracing::info!("停止 EasyTier 核心服务: {}", info.profile);
                    let _ = self.stop(&id);
                }
                stop_profiles.push(info.profile.clone());
            }
        }
        if let Some(profile) = system_profile {
            tracing::info!("停止 EasyTier 系统注册服务: {profile}");
            if let Ok(id) = InstanceId::from_profile(&profile) {
                let _ = self.stop(&id);
            }
        }
        if !stop_profiles.is_empty() {
            tracing::info!("停止配置: {stop_profiles:?}");
        }
        Ok(stop_profiles)
    }

    fn system_service_profiles(&self) -> BTreeSet<String> {
        let mut set = BTreeSet::new();
        for (profile, item) in et_run_info::get_all(self.layout) {
            if item.autostart {
                let config_file = self.layout.et_config_file(&profile);
                if config_file.exists() {
                    set.insert(profile);
                } else {
                    tracing::warn!("跳过并移除不存在的配置: {}", config_file.display());
                    et_run_info::remove(self.layout, &profile);
                }
            }
        }
        set
    }

    /// 对齐 `services.auto_start`：更新自启标记，必要时安装/卸载系统服务。
    pub fn auto_start(&self, profile: &str, enabled: bool) -> Result<(), CoreError> {
        let Some(mut info) = et_run_info::get(self.layout, profile) else {
            return Err(CoreError::ProfileNotFound(profile.to_string()));
        };
        if info.autostart == enabled {
            tracing::info!("开启自启未变更，跳过修改: profile={profile} autostart={enabled}");
            return Ok(());
        }
        let is_running = self.status_by_profile(profile);
        info.autostart = enabled;
        info.use_system_service = enabled;

        if self.facade.system_service().is_none() {
            // 不支持系统服务：仅修改配置，不安装服务。
            info.use_system_service = false;
            et_run_info::put(self.layout, info)?;
            if !self.facade.supports_multi_instance() {
                let all = et_run_info::get_all(self.layout);
                for (_, mut other) in all {
                    if other.autostart && other.profile != profile {
                        other.autostart = false;
                        et_run_info::put(self.layout, other)?;
                    }
                }
            }
            return Ok(());
        }

        let mut auto_start_set = self.system_service_profiles();
        if enabled {
            auto_start_set.insert(profile.to_string());
        } else {
            auto_start_set.remove(profile);
        }

        if is_running {
            if let Ok(id) = InstanceId::from_profile(profile) {
                self.facade.stop_network(&id)?;
            }
        }

        let adapter = self
            .facade
            .system_service()
            .ok_or_else(|| CoreError::Unsupported("system service unavailable".into()))?;
        let service_status = adapter.service_status()?;
        if !auto_start_set.is_empty() {
            tracing::info!("安装/更新 EasyTier 系统服务: profiles={auto_start_set:?}");
            let profiles: Vec<InstanceId> = auto_start_set
                .iter()
                .filter_map(|p| InstanceId::from_profile(p).ok())
                .collect();
            let level = parse_log_level(&info.log_level);
            adapter.install(&profiles, level)?;
            // ProcessAdapter.install 会写入新的 rpc_portal；保留它，避免下面 put 旧 info 时覆盖掉。
            if let Some(portal) = et_run_info::get(self.layout, profile).and_then(|i| i.rpc_portal)
            {
                info.rpc_portal = Some(portal);
            }
        } else if service_status != ServiceStatus::NotInstalled {
            tracing::info!("不存在需要自启配置，卸载系统服务");
            if service_status == ServiceStatus::Running {
                tracing::info!("停止系统服务...");
                let _ = adapter.stop_service();
            }
            adapter.uninstall()?;
        }

        et_run_info::put(self.layout, info)?;
        if is_running {
            if let Ok(id) = InstanceId::from_profile(profile) {
                let toml = self.layout.et_config_file(profile);
                crate::openwrt::prepare_for_profile_start(self.layout, profile);
                self.facade.start_network(&toml, &id)?;
            }
        }
        Ok(())
    }

    /// 对齐 `services.rename_profile`：迁移 `et_run.json` 记录并同步系统服务。
    pub fn rename_profile(&self, old_profile: &str, new_profile: &str) -> Result<(), CoreError> {
        let Some(old_info) = et_run_info::get(self.layout, old_profile) else {
            return Err(CoreError::ProfileNotFound(old_profile.to_string()));
        };
        let auto_start_set = self.system_service_profiles();
        if self.facade.system_service().is_none() || !auto_start_set.contains(old_profile) {
            et_run_info::save(
                self.layout,
                new_profile,
                old_info.rpc_portal.clone(),
                Some(old_info.autostart),
                Some(old_info.use_system_service),
                Some(&old_info.log_level),
            )?;
            et_run_info::remove(self.layout, old_profile);
            return Ok(());
        }

        let adapter = self
            .facade
            .system_service()
            .ok_or_else(|| CoreError::Unsupported("system service unavailable".into()))?;
        let is_running = adapter
            .service_status()
            .map(|s| s == ServiceStatus::Running)
            .unwrap_or(false);
        let mut is_save_new = false;
        let result: Result<(), CoreError> = (|| {
            if is_running {
                let _ = adapter.stop_service();
            }
            let mut set = auto_start_set.clone();
            set.remove(old_profile);
            set.insert(new_profile.to_string());
            et_run_info::save(
                self.layout,
                new_profile,
                None,
                Some(old_info.autostart),
                Some(old_info.use_system_service),
                Some(&old_info.log_level),
            )?;
            is_save_new = true;
            let profiles: Vec<InstanceId> = set
                .iter()
                .filter_map(|p| InstanceId::from_profile(p).ok())
                .collect();
            adapter.install(&profiles, parse_log_level(&old_info.log_level))?;
            // 某些适配器（ProcessAdapter）install 会生成新的 rpc_portal；先读取再写回，避免被旧值覆盖。
            let new_portal = et_run_info::get(self.layout, new_profile)
                .and_then(|i| i.rpc_portal)
                .or_else(|| old_info.rpc_portal.clone());
            et_run_info::save(
                self.layout,
                new_profile,
                new_portal,
                Some(true),
                Some(true),
                None,
            )?;
            et_run_info::remove(self.layout, old_profile);
            Ok(())
        })();
        if result.is_err() && is_save_new {
            et_run_info::remove(self.layout, new_profile);
        }
        result
    }
}

fn parse_log_level(level: &str) -> LogLevel {
    LogLevel::parse(level).unwrap_or(LogLevel::Error)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use std::time::Duration;

    use eui_et::adapter::{EtAdapter, ServiceStatus, SystemServiceControl};
    use eui_et::models::{LogPage, LogQuery, PeerCheckResult, PeerQuery, PeerView};

    struct SystemServiceMock {
        layout: Layout,
    }

    impl EtAdapter for SystemServiceMock {
        fn backend(&self) -> eui_et::CoreBackend {
            eui_et::CoreBackend::Process
        }
        fn system_service(&self) -> Option<&dyn SystemServiceControl> {
            Some(self)
        }
        fn get_version(&self) -> Result<String, CoreError> {
            Ok("2.7.1".into())
        }
        fn start_network(&self, _: &Path, _: &InstanceId) -> Result<(), CoreError> {
            Ok(())
        }
        fn stop_network(&self, _: &InstanceId) -> Result<(), CoreError> {
            Ok(())
        }
        fn status(&self, _: &InstanceId) -> Result<bool, CoreError> {
            Ok(false)
        }
        fn get_peers(&self, _: &InstanceId, _: PeerQuery) -> Result<Vec<PeerView>, CoreError> {
            Ok(vec![])
        }
        fn check_peers(&self, _: Vec<String>, _: Duration) -> Result<PeerCheckResult, CoreError> {
            Ok(PeerCheckResult {
                success: Default::default(),
                fail: vec![],
            })
        }
        fn change_log_level(&self, _: LogLevel) -> Result<(), CoreError> {
            Ok(())
        }
        fn get_logs(&self, _: LogQuery) -> Result<LogPage, CoreError> {
            Ok(LogPage {
                lines: String::new(),
                offset: 0,
                appending: false,
            })
        }
    }

    impl SystemServiceControl for SystemServiceMock {
        fn install(&self, profiles: &[InstanceId], _: LogLevel) -> Result<(), CoreError> {
            let mut map = et_run_info::load(&self.layout);
            for p in profiles {
                let mut info = eui_config::et_run::EtRunInfo::new(p.profile());
                info.rpc_portal = Some("127.0.0.1:19999".into());
                info.autostart = true;
                info.use_system_service = true;
                map.insert(p.profile().to_string(), info);
            }
            // 与 ProcessAdapter.install 一致：直接写 et_run.json。
            let text = serde_json::to_string(&map).unwrap();
            std::fs::create_dir_all(self.layout.data_dir()).unwrap();
            std::fs::write(self.layout.et_run_file(), text).unwrap();
            Ok(())
        }
        fn uninstall(&self) -> Result<(), CoreError> {
            Ok(())
        }
        fn service_status(&self) -> Result<ServiceStatus, CoreError> {
            Ok(ServiceStatus::NotInstalled)
        }
        fn start_service(&self) -> Result<(), CoreError> {
            Ok(())
        }
        fn stop_service(&self) -> Result<(), CoreError> {
            Ok(())
        }
    }

    #[test]
    fn auto_start_preserves_rpc_portal_written_by_system_service_install() {
        let dir = std::env::temp_dir().join(format!(
            "eui-service-autostart-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(dir.join("config")).unwrap();
        std::fs::create_dir_all(dir.join("data")).unwrap();
        let layout = Layout::new(dir.clone());
        let profile = "a.toml";
        std::fs::write(
            layout.et_config_file(profile),
            "instance_name = \"a.toml\"\n",
        )
        .unwrap();
        et_run_info::save(&layout, profile, None, Some(false), Some(false), None).unwrap();

        let adapter = SystemServiceMock {
            layout: layout.clone(),
        };
        let facade = EtFacade::new(Box::new(adapter));
        let svc = InstanceService::new(&layout, &facade);
        svc.auto_start(profile, true).unwrap();

        let info = et_run_info::get(&layout, profile).unwrap();
        assert!(info.autostart);
        assert!(info.use_system_service);
        assert_eq!(info.rpc_portal.as_deref(), Some("127.0.0.1:19999"));

        let safe = dir.parent() == Some(std::env::temp_dir().as_path())
            && dir
                .file_name()
                .and_then(|s| s.to_str())
                .map(|s| s.starts_with("eui-service-autostart-"))
                .unwrap_or(false);
        if safe {
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    struct RecordingAdapter {
        started: std::sync::Mutex<std::collections::HashSet<String>>,
    }

    impl EtAdapter for RecordingAdapter {
        fn backend(&self) -> eui_et::CoreBackend {
            eui_et::CoreBackend::Ffi
        }
        fn supports_multi_instance(&self) -> bool {
            true
        }
        fn get_version(&self) -> Result<String, CoreError> {
            Ok("unknown".into())
        }
        fn start_network(&self, _: &Path, instance: &InstanceId) -> Result<(), CoreError> {
            self.started
                .lock()
                .unwrap()
                .insert(instance.profile().to_string());
            Ok(())
        }
        fn stop_network(&self, instance: &InstanceId) -> Result<(), CoreError> {
            self.started.lock().unwrap().remove(instance.profile());
            Ok(())
        }
        fn status(&self, instance: &InstanceId) -> Result<bool, CoreError> {
            Ok(self.started.lock().unwrap().contains(instance.profile()))
        }
        fn get_peers(&self, _: &InstanceId, _: PeerQuery) -> Result<Vec<PeerView>, CoreError> {
            Ok(vec![])
        }
        fn check_peers(&self, _: Vec<String>, _: Duration) -> Result<PeerCheckResult, CoreError> {
            Ok(PeerCheckResult {
                success: Default::default(),
                fail: vec![],
            })
        }
        fn change_log_level(&self, _: LogLevel) -> Result<(), CoreError> {
            Ok(())
        }
        fn get_logs(&self, _: LogQuery) -> Result<LogPage, CoreError> {
            Ok(LogPage {
                lines: String::new(),
                offset: 0,
                appending: false,
            })
        }
    }

    #[test]
    fn start_all_only_starts_autostart_profiles_and_stop_all_clears() {
        let dir = std::env::temp_dir().join(format!(
            "eui-service-startall-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(dir.join("config")).unwrap();
        std::fs::create_dir_all(dir.join("data")).unwrap();
        let layout = Layout::new(dir.clone());
        for (profile, autostart) in [
            ("a.toml", Some(true)),
            ("b.toml", Some(false)),
            ("c.toml", Some(true)),
        ] {
            std::fs::write(
                layout.et_config_file(profile),
                format!("instance_name = \"{profile}\"\n"),
            )
            .unwrap();
            et_run_info::save(&layout, profile, None, autostart, Some(false), None).unwrap();
        }
        let facade = EtFacade::new(Box::new(RecordingAdapter {
            started: std::sync::Mutex::new(Default::default()),
        }));
        let svc = InstanceService::new(&layout, &facade);
        let started = svc.start_all().unwrap();
        assert_eq!(started, vec!["a.toml".to_string(), "c.toml".to_string()]);
        assert!(svc.status_by_profile("a.toml"));
        assert!(!svc.status_by_profile("b.toml"));
        assert!(svc.status_by_profile("c.toml"));
        let stopped = svc.stop_all().unwrap();
        assert_eq!(stopped, vec!["a.toml".to_string(), "c.toml".to_string()]);
        assert!(!svc.status_by_profile("a.toml"));
        // autostart 标记仍在，再次 start_all 应再次拉起 a/c；b 始终不启动。
        assert_eq!(
            svc.start_all().unwrap(),
            vec!["a.toml".to_string(), "c.toml".to_string()]
        );
        assert!(!svc.status_by_profile("b.toml"));

        let safe = dir.parent() == Some(std::env::temp_dir().as_path())
            && dir
                .file_name()
                .and_then(|s| s.to_str())
                .map(|s| s.starts_with("eui-service-startall-"))
                .unwrap_or(false);
        if safe {
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn auto_start_without_system_service_only_updates_flags() {
        let dir = std::env::temp_dir().join(format!(
            "eui-service-autostart-nosvc-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(dir.join("config")).unwrap();
        std::fs::create_dir_all(dir.join("data")).unwrap();
        let layout = Layout::new(dir.clone());
        let profile = "a.toml";
        std::fs::write(
            layout.et_config_file(profile),
            "instance_name = \"a.toml\"\n",
        )
        .unwrap();
        et_run_info::save(&layout, profile, None, Some(false), Some(false), None).unwrap();

        let facade = EtFacade::new(Box::new(RecordingAdapter {
            started: std::sync::Mutex::new(Default::default()),
        }));
        let svc = InstanceService::new(&layout, &facade);
        svc.auto_start(profile, true).unwrap();
        let info = et_run_info::get(&layout, profile).unwrap();
        assert!(info.autostart);
        assert!(!info.use_system_service);

        let safe = dir.parent() == Some(std::env::temp_dir().as_path())
            && dir
                .file_name()
                .and_then(|s| s.to_str())
                .map(|s| s.starts_with("eui-service-autostart-nosvc-"))
                .unwrap_or(false);
        if safe {
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}
