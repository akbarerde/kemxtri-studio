//! Shared motion for the native shell. AnimationExt respects the app's reduced-motion flag.
use gpui_kit::{Animation, SpringAnimation, SpringConfig, ease_out_quint};
use std::time::Duration;
pub(super) fn ease(ms: u64) -> Animation {
    Animation::new(Duration::from_millis(ms)).with_easing(ease_out_quint())
}
pub(super) fn settle() -> Animation {
    Animation::new(Duration::from_millis(220)).with_easing(|t| {
        let d = t - 1.;
        1. + d * d * (2.35 * d + 1.35)
    })
}
pub(super) fn spring(value: f32) -> SpringAnimation<f32> {
    SpringAnimation::new(SpringConfig::new(520., 39., 1.)).to(value)
}
