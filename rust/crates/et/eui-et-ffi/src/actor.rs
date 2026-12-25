//! `eui-et-ffi` 单线程 actor（12-implementation-plan §M5）：把所有 FFI 调用串行到专属线程执行，
//! 复用 `FfiAdapter` 内置的 `_ffi_cache`（TTL 1s，`run_network_instance`/`retain_network_instance` 后失效）。

use std::sync::mpsc::{self, Sender};
use std::sync::Mutex;
use std::thread::JoinHandle;

use eui_domain::CoreError;

use crate::FfiAdapter;

type Job = Box<dyn FnOnce(&FfiAdapter) + Send + 'static>;

pub struct FfiActor {
    tx: Mutex<Option<Sender<Job>>>,
    handle: Mutex<Option<JoinHandle<()>>>,
}

impl FfiActor {
    pub fn spawn(adapter: FfiAdapter) -> Self {
        let (tx, rx) = mpsc::channel::<Job>();
        let handle = std::thread::Builder::new()
            .name("eui-ffi-actor".to_string())
            .spawn(move || {
                while let Ok(job) = rx.recv() {
                    job(&adapter);
                }
            })
            .expect("spawn ffi actor thread");
        Self {
            tx: Mutex::new(Some(tx)),
            handle: Mutex::new(Some(handle)),
        }
    }

    pub fn call<R, F>(&self, f: F) -> Result<R, CoreError>
    where
        R: Send + 'static,
        F: FnOnce(&FfiAdapter) -> R + Send + 'static,
    {
        let (rtx, rrx) = mpsc::sync_channel(1);
        let wrapped: Job = Box::new(move |adapter| {
            let _ = rtx.send(f(adapter));
        });
        {
            let guard = self
                .tx
                .lock()
                .map_err(|_| CoreError::FfiCallFailed("actor channel poisoned".into()))?;
            let tx = guard
                .as_ref()
                .ok_or_else(|| CoreError::FfiCallFailed("actor shut down".into()))?;
            tx.send(wrapped)
                .map_err(|_| CoreError::FfiCallFailed("actor worker exited".into()))?;
        }
        rrx.recv()
            .map_err(|_| CoreError::FfiCallFailed("actor reply dropped".into()))
    }

    pub fn shutdown(&self) {
        if let Ok(mut guard) = self.tx.lock() {
            guard.take();
        }
        if let Ok(mut h) = self.handle.lock() {
            if let Some(handle) = h.take() {
                let _ = handle.join();
            }
        }
    }
}

impl Drop for FfiActor {
    fn drop(&mut self) {
        self.shutdown();
    }
}
