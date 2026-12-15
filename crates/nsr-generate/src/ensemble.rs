//! Kit / ensemble helpers shared with desktop Generate.

use nsr_core::{InstrumentId, Project};

use crate::styles::GenerateStyle;

pub fn prefer_drum_kit(project: &Project, style: GenerateStyle) -> Option<InstrumentId> {
    let want = style.kit();
    project
        .instruments
        .iter()
        .find(|i| i.name == want)
        .or_else(|| {
            project
                .instruments
                .iter()
                .find(|i| i.kind == nsr_core::InstrumentKind::DrumKit)
        })
        .map(|i| i.id)
}
