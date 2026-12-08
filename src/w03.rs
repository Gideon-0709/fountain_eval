//! Registered W03 replay routes. The existing case ID denotes the public baseline.
use crate::content::Case;

pub const CAPABILITY: &str = "arena_prepared_replay";
pub const SEGMENT_BYTES: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Replay {
    Baseline,
    Whole,
    Segmented,
}

impl Replay {
    pub fn name(self) -> &'static str {
        match self {
            Self::Baseline => "baseline",
            Self::Whole => "prepared-whole",
            Self::Segmented => "prepared-segmented-128",
        }
    }
    pub fn of(case: &Case) -> Self {
        match case.id.rsplit('/').next() {
            Some("prepared-whole") => Self::Whole,
            Some("prepared-segmented-128") => Self::Segmented,
            _ => Self::Baseline,
        }
    }
}

pub fn cases(base: Vec<Case>, focused: bool) -> Vec<Case> {
    let mut out = Vec::new();
    for c in base {
        let w03 = c.workload == "reuse-encode";
        if focused
            && !(matches!(c.width, 1024 | 4096) && (c.family == "V02" || (w03 && c.repairs == 8)))
        {
            continue;
        }
        if w03 {
            for route in [Replay::Whole, Replay::Segmented] {
                let mut variant = c.clone();
                variant.id.push('/');
                variant.id.push_str(route.name());
                variant.requires.push(CAPABILITY.into());
                out.push(variant);
            }
        }
        out.push(c);
    }
    out
}
