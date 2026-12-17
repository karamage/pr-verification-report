//! The report every output format is rendered from.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Verified,
    Mismatch,
    Unverified,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Status::Verified => "確認済み",
            Status::Mismatch => "不一致",
            Status::Unverified => "未確認",
        }
    }
}

/// Why a row is not `verified` (docs/contract.md, "JSON v1 の出力").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    Counterexample,
    AssertionFailed,
    MissingSource,
    MissingCheck,
    Duplicate,
    Invalid,
    Unsupported,
    WrongSource,
    WrongSha,
    WrongRun,
    WrongRevision,
    Skipped,
    Cancelled,
    Timeout,
    ExecutionError,
    NoTests,
    Warning,
    NeedsReview,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Claim {
    Ran,
    NotRun,
}

impl Claim {
    pub fn label(claim: Option<Claim>) -> &'static str {
        match claim {
            Some(Claim::Ran) => "実施",
            Some(Claim::NotRun) => "未実施",
            None => "申告なし",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Actor {
    Ai,
    Ci,
    Human,
}

impl Actor {
    pub fn parse(s: &str) -> Option<Actor> {
        match s {
            "ai" => Some(Actor::Ai),
            "ci" => Some(Actor::Ci),
            "human" => Some(Actor::Human),
            _ => None,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Actor::Ai => "AI",
            Actor::Ci => "CI",
            Actor::Human => "人",
        }
    }
}

/// One input with its expected and observed result. `None` when not recorded
/// or not displayable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Case {
    pub input: Option<String>,
    pub expected: Option<String>,
    pub actual: Option<String>,
}

/// What the owner of a row should do next. Rows of one owner that share a
/// group are merged into one sentence.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Followup {
    /// Nothing to do: the row is verified.
    #[default]
    None,
    /// A counterexample or failed assertion: fix the code or the expectation.
    Fix,
    /// The record is missing, broken or from another run: fix collection and rerun.
    Record,
    /// Something only a person can settle, as a noun phrase.
    Confirm(Vec<Part>),
    /// The check could not finish; the cause to look into, as a noun phrase.
    Rerun(Vec<Part>),
}

/// One row per check of the approved list.
#[derive(Debug, Clone, Serialize)]
pub struct Row {
    pub id: String,
    pub requirement: String,
    pub kind: String,
    pub required: bool,
    pub source: String,
    pub owner: String,
    pub ai_claim: Option<Claim>,
    pub actor: Option<Actor>,
    pub tool: Option<String>,
    pub status: Status,
    pub reason: Option<Reason>,
    pub cases: Vec<Case>,
    pub omitted: u64,
    pub summary: String,
    pub rerun: String,

    /// Presentation details shared by both renderers but not part of JSON v1.
    #[serde(skip)]
    pub detail: Detail,
}

#[derive(Debug, Clone, Default)]
pub struct Detail {
    pub followup: Followup,
    /// Per case: where it came from, e.g. "判定表 `mode` の2行目".
    pub case_origins: Vec<Option<Vec<Part>>>,
    /// For a verified conformance check: "出力方式の照合は10入力で一致しました".
    pub progress: Option<Vec<Part>>,
    /// For a verified check whose cases are matched inputs: the case to show first.
    pub representative: Option<usize>,
    /// For a failed check: how many inputs or tests failed, out of how many.
    pub failed_of: Option<(u64, u64)>,
    /// Cases left out of a mismatch because they were not counterexamples.
    pub unresolved: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    ChangesRequested,
    Hold,
    ReadyForReview,
}

impl Decision {
    pub fn label(self) -> &'static str {
        match self {
            Decision::ChangesRequested => "差し戻し",
            Decision::Hold => "保留",
            Decision::ReadyForReview => "人のレビューへ",
        }
    }
    pub fn exit_code(self) -> u8 {
        match self {
            Decision::ReadyForReview => 0,
            Decision::ChangesRequested => 1,
            Decision::Hold => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Tally {
    pub verified: usize,
    pub mismatch: usize,
    pub unverified: usize,
}

impl Tally {
    pub fn total(&self) -> usize {
        self.verified + self.mismatch + self.unverified
    }
    pub fn add(&mut self, s: Status) {
        match s {
            Status::Verified => self.verified += 1,
            Status::Mismatch => self.mismatch += 1,
            Status::Unverified => self.unverified += 1,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Counts {
    pub required: Tally,
    pub optional: Tally,
}

/// A piece of the next-action sentence: plain text or a literal value that
/// Markdown shows as code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part {
    Text(String),
    Code(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Next {
    pub owner: String,
    /// Sentences without the final full stop, as JSON v1 prints them.
    pub action: Vec<Part>,
    /// Extra sentences for Markdown only, e.g. what already passed.
    pub notes: Vec<Vec<Part>>,
}

impl Next {
    pub fn action_text(&self) -> String {
        plain(&self.action)
    }
}

pub fn plain(parts: &[Part]) -> String {
    parts
        .iter()
        .map(|p| match p {
            Part::Text(s) | Part::Code(s) => s.as_str(),
        })
        .collect()
}

/// A source declared by the policy, with what was learned about its record.
#[derive(Debug, Clone)]
pub struct SourceView {
    pub id: String,
    pub rerun: String,
    pub tool: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Report {
    pub repository: String,
    pub pr: Option<u64>,
    pub sha: String,
    pub run: String,
    pub revision: String,
    pub decision: Decision,
    pub next: Next,
    pub counts: Counts,
    /// Ordered for display: mismatch, required unverified, optional
    /// unverified, verified; declaration order within each group.
    pub checks: Vec<Row>,
    pub out_of_scope: Vec<String>,
    pub warnings: Vec<String>,
    pub sources: Vec<SourceView>,
}
