use super::{FocusObservation, InjectionError, InjectionOutcome, PlatformEngine};
use crate::protocol::{now_ms, InjectionStrategy};

pub struct FallbackEngine;

impl FallbackEngine {
    pub fn new() -> Self {
        Self
    }
}

impl PlatformEngine for FallbackEngine {
    fn detect_focus(&self) -> FocusObservation {
        FocusObservation {
            input_ready: false,
            active_app: std::env::consts::OS.to_string(),
            window_title: String::new(),
            last_active_ms: now_ms(),
            detector_note: "unsupported_platform_receiver".to_string(),
        }
    }

    fn inject_text(
        &self,
        _text: &str,
        _press_enter: bool,
        _strategy: InjectionStrategy,
    ) -> Result<InjectionOutcome, InjectionError> {
        Err(InjectionError {
            code: "PLATFORM_NOT_SUPPORTED".to_string(),
            message: format!(
                "当前平台 ({}) 暂未实现接收端文本注入引擎，请将本设备切换为「输入模式」",
                std::env::consts::OS
            ),
        })
    }
}
