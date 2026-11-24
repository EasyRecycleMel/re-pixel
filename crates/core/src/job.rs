//! The states an enhancement job moves through, as reported to the interface and to automation.

use serde::{Deserialize, Serialize};

/// Where a job stands. `Finished`, `Failed` and `Cancelled` are final.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "state")]
pub enum JobState {
    /// Waiting for a worker.
    Queued,
    /// Running; `done` of `total` units (tiles, for a tiled job) are complete.
    Running { done: u32, total: u32 },
    /// Completed; its result is available.
    Finished,
    /// Ended with an error the user can read.
    Failed { message: String },
    /// Stopped on request; no result is kept.
    Cancelled,
}

impl JobState {
    /// Whether the job can change no further.
    pub fn is_final(&self) -> bool {
        matches!(self, JobState::Finished | JobState::Failed { .. } | JobState::Cancelled)
    }

    /// Progress from 0 to 1 while running, 1 when finished, `None` otherwise.
    pub fn fraction(&self) -> Option<f32> {
        match self {
            JobState::Running { done, total } if *total > 0 => Some((*done).min(*total) as f32 / *total as f32),
            JobState::Running { .. } => Some(0.0),
            JobState::Finished => Some(1.0),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn final_states() {
        assert!(!JobState::Queued.is_final());
        assert!(!JobState::Running { done: 1, total: 2 }.is_final());
        assert!(JobState::Finished.is_final());
        assert!(JobState::Cancelled.is_final());
        assert!(JobState::Failed { message: "x".into() }.is_final());
    }

    #[test]
    fn fraction_is_clamped_and_total_zero_is_safe() {
        assert_eq!(JobState::Running { done: 5, total: 4 }.fraction(), Some(1.0));
        assert_eq!(JobState::Running { done: 0, total: 0 }.fraction(), Some(0.0));
        assert_eq!(JobState::Queued.fraction(), None);
    }
}
