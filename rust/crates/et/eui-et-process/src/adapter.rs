//! Process 实现（对齐 `core_adapter` / `core_foreground_adapter` / `core_background_adapter`）。

use std::path::{Path, PathBuf};

use eui_config::{et_run, Layout};
use eui_domain::{CoreError, InstanceId};
use eui_et::adapter::{EtAdapter, ServiceStatus, SystemServiceControl};
use eui_et::mapping;
use eui_et::models::{LogLevel, LogPage, LogQuery, PeerCheckResult, PeerQuery, PeerView};
use eui_et::CoreBackend;
use eui_process::{command, pid, spawn, status, stop};

use crate::{check_peers, cmd, port, service};

pub struct ProcessAdapter {
    cli_path: PathBuf,
    core_path: PathBuf,
    layout: Layout,
    allow_system_service: bool,
}

impl ProcessAdapter {
    pub fn new(
        cli_path: impl Into<PathBuf>,
        core_path: impl Into<PathBuf>,
        layout: Layout,
    ) -> Self {
        // 对齐旧 Python `CoreAdapter.get_service_adapter()`：fnOS / Docker 不注册系统服务。
        let allow_system_service =
            !(eui_platform::env::is_fn_system_runtime() || eui_platform::env::is_docker());
        Self::new_with_system_service(cli_path, core_path, layout, allow_system_service)
    }

    fn new_with_system_service(
        cli_path: impl Into<PathBuf>,
        core_path: impl Into<PathBuf>,
        layout: Layout,
        allow_system_service: bool,
    ) -> Self {
        let cli_path = cli_path.into();
        let core_path = core_path.into();
        // 解压/安装/自更新后 core/cli 可能丢失执行位（旧 Python 在
        // CoreAdapter.__init__ 中统一 chmod +x，这里保持同样语义）。
        let _ = eui_process::exec::ensure_executable(&cli_path);
        let _ = eui_process::exec::ensure_executable(&core_path);
        Self {
            cli_path,
            core_path,
            layout,
            allow_system_service,
        }
    }

    fn active_path(&self, configured: &Path) -> PathBuf {
        // 用户可通过界面下载/切换 core 到可写 core_dir；若该目录出现同名文件，
        // 即使启动时回退到了内置只读 core（如 macOS .app Resources/core），也优先使用新文件。
        if let Some(name) = configured.file_name() {
            let primary = self.layout.core_dir().join(name);
            if primary.is_file() {
                return primary;
            }
        }
        configured.to_path_buf()
    }

    fn cli(&self) -> String {
        let path = self.active_path(&self.cli_path);
        let _ = eui_process::exec::ensure_executable(&path);
        path.to_string_lossy().into_owned()
    }

    fn core(&self) -> String {
        let path = self.active_path(&self.core_path);
        let _ = eui_process::exec::ensure_executable(&path);
        path.to_string_lossy().into_owned()
    }

    fn portal(&self, instance: &InstanceId) -> Result<String, CoreError> {
        let map = et_run::load(&self.layout.et_run_file())?;
        let Some(info) = map.get(instance.profile()) else {
            tracing::debug!("未找到配置元数据：{}", instance.profile());
            return Err(CoreError::RpcNotReady(instance.profile().to_string()));
        };
        info.rpc_portal
            .clone()
            .filter(|p| !p.is_empty())
            .ok_or_else(|| {
                tracing::debug!("元数据没有rpc信息：{}", instance.profile());
                CoreError::RpcNotReady(instance.profile().to_string())
            })
    }

    fn run(&self, argv: &[String]) -> Result<std::process::Output, CoreError> {
        let args: Vec<&str> = argv[1..].iter().map(|s| s.as_str()).collect();
        let out = command::run_cmd(&argv[0], &args).map_err(CoreError::from)?;
        if !out.status.success() {
            let msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
            let stdout_msg = String::from_utf8_lossy(&out.stdout).trim().to_string();
            return Err(CoreError::CliFailed(if msg.is_empty() {
                stdout_msg
            } else {
                msg
            }));
        }
        Ok(out)
    }

    fn use_system_service(&self, profile: &str) -> bool {
        et_run::load(&self.layout.et_run_file())
            .ok()
            .and_then(|m| m.get(profile).map(|i| i.use_system_service))
            .unwrap_or(false)
    }
}

impl EtAdapter for ProcessAdapter {
    fn backend(&self) -> CoreBackend {
        CoreBackend::Process
    }

    fn system_service(&self) -> Option<&dyn SystemServiceControl> {
        if self.allow_system_service {
            Some(self)
        } else {
            None
        }
    }

    fn get_version(&self) -> Result<String, CoreError> {
        // 对齐 `CoreForegroundAdapter.get_version`：`app_settings.et_version` 优先于二进制 `--version`。
        if let Ok(settings) = eui_config::settings::AppSettings::load(&self.layout.setting_file()) {
            if let Some(mark) = settings.et_version.filter(|s| !s.is_empty()) {
                return Ok(mark);
            }
        }
        let out = self.run(&cmd::version_cmd(&self.core())).map_err(|e| {
            tracing::error!("获取ET版本失败: {e}");
            e
        })?;
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        Ok(s.replace("easytier-core ", "v"))
    }

    fn start_network(&self, toml_path: &Path, instance: &InstanceId) -> Result<(), CoreError> {
        if self.use_system_service(instance.profile()) {
            if self.service_status()? == ServiceStatus::NotInstalled {
                return Err(CoreError::StartFailed("service.not_registered".into()));
            }
            tracing::info!("启动 EasyTier 系统服务 (profile={})", instance.profile());
            self.start_service()?;
            return Ok(());
        }
        let p = port::get_available_port(16888, 65535)?;
        let portal = format!("127.0.0.1:{p}");
        let run_map_before = et_run::load(&self.layout.et_run_file()).ok();
        let info_before = run_map_before
            .as_ref()
            .and_then(|m| m.get(instance.profile()));
        let log_level = info_before
            .map(|i| i.log_level.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("error")
            .to_string();
        let argv = cmd::start_cmd(
            &self.core(),
            &toml_path.to_string_lossy(),
            &portal,
            &self.layout.log_dir().to_string_lossy(),
            &log_level,
        );
        let args: Vec<&str> = argv[1..].iter().map(|s| s.as_str()).collect();
        let child_pid = spawn::spawn_detached(&argv[0], &args)?;
        tracing::info!(
            "启动 EasyTier 实例: profile={} pid={} portal={} log_level={}",
            instance.profile(),
            child_pid,
            portal,
            log_level
        );
        let pf = self.layout.et_pid_file(Some(instance.profile()));
        pid::write_pid_file(&pf, child_pid)?;
        if let Ok(mut meta) = pid::ProcessMeta::capture(child_pid) {
            meta.argv_hash = Some(pid::hash_argv(&argv));
            meta.rpc_portal = Some(portal.clone());
            meta.profile = Some(instance.profile().to_string());
            let _ = meta.save(&pid::meta_file_for(&pf));
        }

        let mut map = et_run::load(&self.layout.et_run_file())?;
        let info = map
            .entry(instance.profile().to_string())
            .or_insert_with(|| et_run::EtRunInfo::new(instance.profile()));
        info.rpc_portal = Some(portal);
        info.use_system_service = false;
        et_run::save(&self.layout.et_run_file(), &map)?;
        Ok(())
    }

    fn stop_network(&self, instance: &InstanceId) -> Result<(), CoreError> {
        if self.use_system_service(instance.profile()) {
            if self.service_status()? != ServiceStatus::NotInstalled {
                tracing::info!("停止 EasyTier 系统服务 (profile={})", instance.profile());
                self.stop_service()?;
            }
            return Ok(());
        }
        let pf = self.layout.et_pid_file(Some(instance.profile()));
        let st = status::status_from_pid_file(&pf, None);
        if st.running {
            tracing::info!(
                "停止 EasyTier 实例: profile={} pid={:?}",
                instance.profile(),
                st.pid
            );
            if let Some(p) = st.pid {
                stop::stop_process(p)?;
            }
        }
        let _ = std::fs::remove_file(&pf);
        let _ = std::fs::remove_file(pid::meta_file_for(&pf));
        Ok(())
    }

    fn status(&self, instance: &InstanceId) -> Result<bool, CoreError> {
        if self.use_system_service(instance.profile()) {
            return Ok(matches!(self.service_status()?, ServiceStatus::Running));
        }
        let pf = self.layout.et_pid_file(Some(instance.profile()));
        Ok(status::status_from_pid_file(&pf, None).running)
    }

    fn get_peers(
        &self,
        instance: &InstanceId,
        opts: PeerQuery,
    ) -> Result<Vec<PeerView>, CoreError> {
        let portal = match self.portal(instance) {
            Ok(p) if !p.is_empty() => p,
            _ => return Ok(Vec::new()),
        };
        // 对齐 Python：仅当 `relay_path or proxy_info` 走 route list，否则走 peer。
        if !opts.relay_path && !opts.proxy_info {
            let out = match self.run(&cmd::peer_query_cmd(&self.cli(), &portal)) {
                Ok(o) => o,
                Err(CoreError::CliFailed(msg)) if msg.contains("failed to connect to server") => {
                    return Ok(Vec::new());
                }
                Err(e) => return Err(e),
            };
            return Ok(mapping::peers_from_peer_list(&String::from_utf8_lossy(
                &out.stdout,
            )));
        }

        let out = match self.run(&cmd::route_query_cmd(&self.cli(), &portal)) {
            Ok(o) => o,
            Err(CoreError::CliFailed(msg)) if msg.contains("failed to connect to server") => {
                return Ok(Vec::new());
            }
            Err(e) => return Err(e),
        };
        let s = String::from_utf8_lossy(&out.stdout).to_string();
        let mut views = mapping::peers_from_route_list(&s, &opts);
        if opts.proxy_info {
            match self.run(&cmd::proxy_query_cmd(&self.cli(), &portal)) {
                Ok(pout) => {
                    let ps = String::from_utf8_lossy(&pout.stdout);
                    mapping::apply_proxy_map(&mut views, &mapping::group_proxy_map(&ps));
                }
                Err(e) => tracing::debug!("获取proxy信息失败: {e}"),
            }
        }
        Ok(views)
    }

    fn check_peers(
        &self,
        uris: Vec<String>,
        max_wait: std::time::Duration,
    ) -> Result<PeerCheckResult, CoreError> {
        check_peers::check_peers(&self.core(), &self.cli(), &uris, max_wait)
    }

    fn change_log_level(&self, level: LogLevel) -> Result<(), CoreError> {
        // 对齐 Python `CoreAdapter.change_log_level`：仅对当前处于运行中的前台实例调用 CLI；
        // 已停止实例的 et_run 仍保留旧 rpc_portal，直接调用会报 “failed to connect to server”。
        let map = et_run::load(&self.layout.et_run_file())?;
        for (profile, info) in map {
            if info.use_system_service {
                continue;
            }
            let Ok(id) = InstanceId::from_profile(&profile) else {
                continue;
            };
            if !self.status(&id).unwrap_or(false) {
                continue;
            }
            if let Some(portal) = &info.rpc_portal {
                let core_level = level.to_core_level();
                let argv = cmd::logger_set_cmd(&self.cli(), portal, core_level);
                tracing::info!("设置日志级别命令： {}", argv.join(" "));
                match self.run(&argv) {
                    Ok(out) if out.status.success() => {
                        tracing::info!(
                            "调整 EasyTier 实例日志级别: profile={profile} level={core_level}"
                        );
                    }
                    Ok(out) => {
                        tracing::warn!(
                            "调整 EasyTier 实例日志级别失败: profile={profile} level={core_level}: {}",
                            String::from_utf8_lossy(&out.stderr).trim()
                        );
                    }
                    Err(e) => {
                        tracing::warn!(
                            "调整 EasyTier 实例日志级别失败: profile={profile} level={core_level}: {e}"
                        );
                        return Err(e);
                    }
                }
            }
        }
        Ok(())
    }

    fn get_logs(&self, query: LogQuery) -> Result<LogPage, CoreError> {
        let path = self.layout.log_dir().join("easytier.log");
        let content = std::fs::read_to_string(&path).unwrap_or_default();
        let lines: Vec<&str> = content.lines().collect();
        let n = (query.lines.max(1) as usize).min(lines.len());
        let tail = &lines[lines.len() - n..];
        Ok(LogPage {
            lines: tail.join("\n"),
            offset: content.len() as u64,
            appending: false,
        })
    }
}

impl SystemServiceControl for ProcessAdapter {
    fn install(&self, profiles: &[InstanceId], log_level: LogLevel) -> Result<(), CoreError> {
        if profiles.is_empty() {
            return Err(CoreError::ProfileInvalid(
                "no_config_for_system_service".to_string(),
            ));
        }
        let mut names = Vec::new();
        let mut cfg_args: Vec<String> = Vec::new();
        for inst in profiles {
            let cfg_path = self.layout.et_config_file(inst.profile());
            if cfg_path.exists() {
                cfg_args.push("-c".to_string());
                cfg_args.push(cfg_path.to_string_lossy().to_string());
            }
            names.push(inst.profile().to_string());
        }

        let p = port::get_available_port(16999, 65535)?;
        let portal = format!("127.0.0.1:{p}");
        let desc = format!("易组网-启动配置:{}", names.join(","));
        let version = self.get_version().unwrap_or_default();
        let use_core_args = service::needs_core_args(&version);
        let level = log_level.to_core_level();

        let argv = cmd::service_install_cmd(
            &self.cli(),
            &self.core(),
            "EasyTier-EUI",
            &desc,
            &self.layout.data_dir().to_string_lossy(),
            &portal,
            &self.layout.log_dir().to_string_lossy(),
            if level.is_empty() { "error" } else { level },
            &cfg_args,
            use_core_args,
        );
        self.run(&argv)?;

        let run_file = self.layout.et_run_file();
        let mut map = et_run::load(&run_file)?;
        for name in &names {
            let info = map
                .entry(name.clone())
                .or_insert_with(|| et_run::EtRunInfo::new(name));
            info.rpc_portal = Some(portal.clone());
            info.autostart = true;
            info.use_system_service = true;
        }
        et_run::save(&run_file, &map)?;
        Ok(())
    }

    fn uninstall(&self) -> Result<(), CoreError> {
        let _ = self.run(&cmd::service_uninstall_cmd(&self.cli()))?;
        Ok(())
    }

    fn service_status(&self) -> Result<ServiceStatus, CoreError> {
        let out = self.run(&cmd::service_status_cmd(&self.cli()))?;
        service::parse_service_status(&String::from_utf8_lossy(&out.stdout))
    }

    fn start_service(&self) -> Result<(), CoreError> {
        let _ = self.run(&cmd::service_start_cmd(&self.cli()))?;
        Ok(())
    }

    fn stop_service(&self) -> Result<(), CoreError> {
        let _ = self.run(&cmd::service_stop_cmd(&self.cli()))?;
        Ok(())
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn new_restores_execute_bits_on_core_and_cli() {
        use std::os::unix::fs::PermissionsExt;

        let dir = std::env::temp_dir().join(format!(
            "eui-process-adapter-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let core = dir.join("easytier-core");
        let cli = dir.join("easytier-cli");
        std::fs::write(&core, b"core").unwrap();
        std::fs::write(&cli, b"cli").unwrap();
        for path in [&core, &cli] {
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o644)).unwrap();
        }

        let _adapter = ProcessAdapter::new(&cli, &core, Layout::new(&dir));
        for path in [&core, &cli] {
            let mode = std::fs::metadata(path).unwrap().permissions().mode();
            assert_eq!(mode & 0o111, 0o111, "missing execute bits: {path:?}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fnos_disables_system_service() {
        let dir = std::env::temp_dir().join(format!(
            "eui-process-adapter-svc-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let cli = dir.join("easytier-cli");
        let core = dir.join("easytier-core");

        let disabled =
            ProcessAdapter::new_with_system_service(&cli, &core, Layout::new(&dir), false);
        assert!(disabled.system_service().is_none());

        let enabled = ProcessAdapter::new_with_system_service(&cli, &core, Layout::new(&dir), true);
        assert!(enabled.system_service().is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
