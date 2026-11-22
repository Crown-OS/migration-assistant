//! Progress reported from the install thread to the UI.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Shrinking,
    CreatingStaging,
    CopyingPayload,
    SavingChoices,
    WritingBootEntry,
}

impl Stage {
    pub const ALL: [Self; 5] = [
        Self::Shrinking,
        Self::CreatingStaging,
        Self::CopyingPayload,
        Self::SavingChoices,
        Self::WritingBootEntry,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Shrinking => "Making room on this PC's drive",
            Self::CreatingStaging => "Preparing a place for the installer",
            Self::CopyingPayload => "Copying CrownOS onto this PC",
            Self::SavingChoices => "Saving your choices",
            Self::WritingBootEntry => "Setting this PC to start the CrownOS installer",
        }
    }

    /// Share of the overall bar; the gigabyte copy dominates.
    const fn weight(self) -> f64 {
        match self {
            Self::Shrinking => 0.15,
            Self::CreatingStaging => 0.05,
            Self::CopyingPayload => 0.70,
            Self::SavingChoices => 0.04,
            Self::WritingBootEntry => 0.06,
        }
    }

    /// Overall completion with this stage `within` of the way through. Normalized, so the bar
    /// always ends at exactly one.
    pub fn overall_fraction(self, within: f64) -> f64 {
        let total: f64 = Self::ALL.iter().map(|stage| stage.weight()).sum();
        let before: f64 = Self::ALL
            .iter()
            .take_while(|stage| **stage != self)
            .map(|stage| stage.weight())
            .sum();
        ((before + self.weight() * within.clamp(0.0, 1.0)) / total).clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Success {
    pub allocated_bytes: u64,
    /// Where the payload was staged, in words for the final screen.
    pub staged_to: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Update {
    Stage(Stage),
    Progress {
        stage: Stage,
        within: f64,
        detail: String,
    },
    Log(String),
    Finished(Success),
    Failed {
        message: String,
        rolled_back: Vec<String>,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overall_progress_starts_at_zero_never_goes_backwards_and_ends_at_one() {
        assert_eq!(Stage::ALL[0].overall_fraction(0.0), 0.0);
        let mut last = 0.0_f64;
        for stage in Stage::ALL {
            for step in 0..=10 {
                let fraction = stage.overall_fraction(f64::from(step) / 10.0);
                assert!(
                    fraction >= last - 1e-9,
                    "{stage:?} at {step}/10 went backwards"
                );
                last = fraction;
            }
        }
        assert!((last - 1.0).abs() < 1e-9, "progress ended at {last}");
    }

    #[test]
    fn every_stage_has_a_label_and_a_share() {
        for stage in Stage::ALL {
            assert!(!stage.label().is_empty());
            assert!(stage.weight() > 0.0);
        }
    }
}
