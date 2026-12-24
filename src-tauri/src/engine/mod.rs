use crate::protocol::InjectionStrategy;

#[derive(Debug, Clone)]
pub struct FocusObservation {
    pub input_ready: bool,
    pub active_app: String,
    pub window_title: String,
    pub last_active_ms: u64,
    pub detector_note: String,
}

#[derive(Debug, Clone)]
pub struct InjectionOutcome {
    pub method_used: String,
}

#[derive(Debug, Clone)]
pub struct InjectionError {
    pub code: String,
    pub message: String,
}

pub trait PlatformEngine: Send + Sync {
    fn detect_focus(&self) -> FocusObservation;
    fn inject_text(
        &self,
        text: &str,
        press_enter: bool,
        strategy: InjectionStrategy,
    ) -> Result<InjectionOutcome, InjectionError>;
}

#[cfg(windows)]
mod windows;

#[cfg(not(windows))]
mod fallback;

pub fn create_platform_engine() -> Box<dyn PlatformEngine> {
    #[cfg(windows)]
    {
        Box::new(windows::WindowsEngine::new())
    }
    #[cfg(not(windows))]
    {
        Box::new(fallback::FallbackEngine::new())
    }
}
