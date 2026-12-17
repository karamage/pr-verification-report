//! What an adapter concludes about one check.

use crate::model::{Case, Detail, Followup, Reason, Status};

#[derive(Debug, Clone)]
pub struct Verdict {
    pub status: Status,
    pub reason: Option<Reason>,
    pub summary: String,
    pub cases: Vec<Case>,
    pub omitted: u64,
    pub detail: Detail,
}

impl Verdict {
    pub fn verified(summary: String) -> Verdict {
        Verdict {
            status: Status::Verified,
            reason: None,
            summary,
            cases: Vec::new(),
            omitted: 0,
            detail: Detail::default(),
        }
    }

    pub fn unverified(reason: Reason, summary: String, followup: Followup) -> Verdict {
        Verdict {
            status: Status::Unverified,
            reason: Some(reason),
            summary,
            cases: Vec::new(),
            omitted: 0,
            detail: Detail { followup, ..Detail::default() },
        }
    }

    pub fn mismatch(reason: Reason, summary: String) -> Verdict {
        Verdict {
            status: Status::Mismatch,
            reason: Some(reason),
            summary,
            cases: Vec::new(),
            omitted: 0,
            detail: Detail { followup: Followup::Fix, ..Detail::default() },
        }
    }
}

/// Verdicts for every check of one source, in declaration order, plus warnings.
#[derive(Debug, Default)]
pub struct SourceVerdicts {
    pub verdicts: Vec<Verdict>,
    pub warnings: Vec<String>,
}
