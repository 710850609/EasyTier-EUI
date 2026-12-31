//! Rust → Kotlin 回调桥（`AndroidHooks` 静态方法）与设置同步。
//!
//! 关键：Android 上从 Rust 工作线程/JNI 新附着线程直接 `FindClass` 找不到应用类加载器，
//! 因此必须在 Kotlin 调用进入的 JNI 线程（`NativeBridge.init`）预先缓存 `AndroidHooks`
//! 全局类引用，后台线程复用该 GlobalRef 调用静态方法；未捕获 JVM（桌面单测）时安全降级。

use std::sync::OnceLock;

use jni::objects::{GlobalRef, JObject, JString, JValue};
use jni::JavaVM;

use crate::adapter::VpnBridge;

static JVM: OnceLock<JavaVM> = OnceLock::new();
static HOOKS_CLASS_REF: OnceLock<GlobalRef> = OnceLock::new();

const HOOKS_CLASS: &str = "com/github/u710850609/easytiereui/AndroidHooks";

/// 在 Kotlin 进入的 JNI 线程调用（`NativeBridge.init`）：捕获 JVM 与应用类全局引用。
pub fn capture_jvm(env: &mut jni::JNIEnv) {
    if JVM.get().is_none() {
        if let Ok(vm) = env.get_java_vm() {
            let _ = JVM.set(vm);
        }
    }
    if HOOKS_CLASS_REF.get().is_none() {
        match env.find_class(HOOKS_CLASS) {
            Ok(cls) => match env.new_global_ref(&cls) {
                Ok(global) => {
                    let _ = HOOKS_CLASS_REF.set(global);
                }
                Err(_) => {
                    let _ = env.exception_clear();
                }
            },
            Err(_) => {
                let _ = env.exception_clear();
            }
        }
    }
}

fn with_env_value<T, F>(f: F) -> Option<T>
where
    F: FnOnce(&mut jni::JNIEnv) -> jni::errors::Result<T>,
{
    let vm = JVM.get()?;
    let mut guard = vm.attach_current_thread().ok()?;
    match f(&mut guard) {
        Ok(value) => Some(value),
        Err(_) => {
            // 清理挂起的 Java 异常，避免污染后续 JNI 调用。
            let _ = guard.exception_clear();
            None
        }
    }
}

fn with_env<F>(f: F) -> bool
where
    F: FnOnce(&mut jni::JNIEnv) -> jni::errors::Result<()>,
{
    with_env_value(f).is_some()
}

fn hooks_class() -> Option<&'static GlobalRef> {
    HOOKS_CLASS_REF.get()
}

fn call_static_string_void(method: &str, value: &str) {
    let ok = with_env(|env| {
        let Some(class) = hooks_class() else {
            return Ok(());
        };
        let s = env.new_string(value)?;
        env.call_static_method(
            class,
            method,
            "(Ljava/lang/String;)V",
            &[JValue::Object(s.as_ref())],
        )?;
        Ok(())
    });
    if !ok {
        tracing::error!("调用 Android 钩子失败: {method}");
    }
}

fn call_static_bool_void(method: &str, enabled: bool) {
    let ok = with_env(|env| {
        let Some(class) = hooks_class() else {
            return Ok(());
        };
        env.call_static_method(
            class,
            method,
            "(Z)V",
            &[JValue::Bool(if enabled { 1 } else { 0 })],
        )?;
        Ok(())
    });
    if !ok {
        tracing::error!("调用 Android 钩子失败: {method}");
    }
}

fn call_static_void(method: &str) {
    let ok = with_env(|env| {
        let Some(class) = hooks_class() else {
            return Ok(());
        };
        env.call_static_method(class, method, "()V", &[])?;
        Ok(())
    });
    if !ok {
        tracing::error!("调用 Android 钩子失败: {method}");
    }
}

pub fn start_vpn(payload_json: &str) {
    call_static_string_void("startVpn", payload_json);
}

pub fn stop_vpn(stop_network: bool) {
    call_static_bool_void("stopVpn", stop_network);
}

pub fn stop_vpn_interface() {
    call_static_void("stopVpnInterface");
}

pub fn show_notification(instance_name: &str, title: &str, text: &str) {
    with_env(|env| {
        let Some(class) = hooks_class() else {
            return Ok(());
        };
        let name = env.new_string(instance_name)?;
        let title = env.new_string(title)?;
        let text = env.new_string(text)?;
        env.call_static_method(
            class,
            "showNotification",
            "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
            &[
                JValue::Object(name.as_ref()),
                JValue::Object(title.as_ref()),
                JValue::Object(text.as_ref()),
            ],
        )?;
        Ok(())
    });
}

pub fn get_device_name() -> Option<String> {
    with_env_value(|env| {
        let Some(class) = hooks_class() else {
            return Ok(String::new());
        };
        let value = env.call_static_method(class, "getDeviceName", "()Ljava/lang/String;", &[])?;
        let obj: JObject = value.l()?;
        let jstr = JString::from(obj);
        let text = env.get_string(&jstr)?;
        Ok(text.to_string_lossy().into_owned())
    })
    .filter(|s| !s.trim().is_empty())
}

pub fn is_chinese_locale() -> bool {
    with_env_value(|env| {
        let Some(class) = hooks_class() else {
            return Ok(false);
        };
        env.call_static_method(class, "isChineseLocale", "()Z", &[])?
            .z()
    })
    .unwrap_or(false)
}

pub fn set_log_level(level: &str) {
    call_static_string_void("setLogLevel", level);
}

pub fn set_webview_debug(enabled: bool) {
    call_static_bool_void("setWebviewDebug", enabled);
}

pub fn set_ignore_ssl_errors(enabled: bool) {
    call_static_bool_void("setIgnoreSslErrors", enabled);
}

pub fn set_https_enabled(enabled: bool) {
    call_static_bool_void("setHttpsEnabled", enabled);
}

/// 生产实现：把 `AndroidFfiAdapter` 的 VPN/通知/设备名回调转发给 Kotlin。
pub struct JniAndroidBridge;

impl VpnBridge for JniAndroidBridge {
    fn start_vpn(&self, payload_json: &str) {
        start_vpn(payload_json);
    }

    fn stop_vpn(&self, stop_network: bool) {
        stop_vpn(stop_network);
    }

    fn stop_vpn_interface(&self) {
        stop_vpn_interface();
    }

    fn show_notification(&self, instance_name: &str, title: &str, text: &str) {
        show_notification(instance_name, title, text);
    }

    fn get_device_name(&self) -> Option<String> {
        get_device_name()
    }

    fn is_chinese(&self) -> bool {
        is_chinese_locale()
    }
}
