use anyhow::Result;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "linux")]
pub use linux::KeyboardManager;
#[cfg(target_os = "macos")]
pub use macos::KeyboardManager;
#[cfg(target_os = "windows")]
pub use windows::KeyboardManager;

pub fn start_keyboard() -> Result<KeyboardManager> {
    KeyboardManager::new()
}

/// Platforms that intercept Caps Lock purely in software need no extra work when
/// remapping is toggled; macOS overrides this to hand Caps Lock back to the system.
#[cfg(not(target_os = "macos"))]
impl KeyboardManager {
    pub fn set_enabled(&self, _enabled: bool) -> Result<()> {
        Ok(())
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn elevate_input_thread() {
    use thread_priority::unix::{
        thread_native_id, RealtimeThreadSchedulePolicy, ThreadSchedulePolicy,
    };
    use thread_priority::ThreadPriority;

    let realtime = ThreadSchedulePolicy::Realtime(RealtimeThreadSchedulePolicy::RoundRobin);
    if let Err(error) = thread_priority::unix::set_thread_priority_and_policy(
        thread_native_id(),
        ThreadPriority::Max,
        realtime,
    ) {
        // Desktop users rarely hold CAP_SYS_NICE, but rtkit (installed alongside
        // PipeWire) hands realtime priority to threads of the active session.
        #[cfg(target_os = "linux")]
        if let Err(rtkit_error) = linux::rtkit_realtime() {
            // Every keyboard worker asks, so only the first refusal is worth a warning.
            static WARNED: std::sync::Once = std::sync::Once::new();
            WARNED.call_once(|| {
                log::warn!(
                    "realtime input priority denied ({error}; rtkit: {rtkit_error}); \
                     keyboard threads run at normal priority"
                )
            });
        }

        #[cfg(target_os = "macos")]
        if let Err(fallback_error) = ThreadPriority::Max.set_for_current() {
            log::warn!(
                "could not elevate input thread priority ({error}); fallback failed ({fallback_error})"
            );
        }
    }
}
