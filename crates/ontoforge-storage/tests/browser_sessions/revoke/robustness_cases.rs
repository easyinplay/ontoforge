//! Closed literal case data for T4 revocation robustness coverage, exactly
//! per 13-B3H-03-T4-PLAN.md (16 shared + 2 SQLite-only). GREEN-on-add on the
//! already-accepted T1/T2 guards; no new production behavior is specified.

use self::Config::*;
use self::Field::*;
use self::Outcome::*;
use super::super::BindVal;

/// Closed column mapping for bound patches; never caller SQL.
#[derive(Clone, Copy)]
pub(super) enum Field {
    PrincipalId,
    Snapshot,
    CreatedAt,
    Generation,
    Revision,
    RevokedAt,
}

impl Field {
    pub(super) fn column(self) -> &'static str {
        match self {
            Self::PrincipalId => "principal_id",
            Self::Snapshot => "snapshot",
            Self::CreatedAt => "created_at",
            Self::Generation => "generation",
            Self::Revision => "revision",
            Self::RevokedAt => "revoked_at",
        }
    }
}

/// Which key ring / policy the case's revoke view is built with.
#[derive(Clone, Copy)]
pub(super) enum Config {
    Normal,
    EmptyKeys,
    WrongEpoch,
    WrongFingerprint,
}

/// Exact expected outcome. `Mutated(N)` = Ok plus marker N and revision 10;
/// `Noop` = Ok with no persisted change; `Unavailable` = error, no change.
#[derive(Clone, Copy)]
pub(super) enum Outcome {
    Mutated(i64),
    Noop,
    Unavailable,
}

pub(super) struct Case {
    pub(super) name: &'static str,
    pub(super) config: Config,
    /// `None` means the existing `Failing` clock.
    pub(super) now: Option<i64>,
    pub(super) patches: Vec<(Field, BindVal)>,
    pub(super) outcome: Outcome,
}

const N: Option<i64> = None;

fn c(
    name: &'static str,
    config: Config,
    now: Option<i64>,
    patches: Vec<(Field, BindVal)>,
    outcome: Outcome,
) -> Case {
    Case {
        name,
        config,
        now,
        patches,
        outcome,
    }
}

/// Malformed counters plus an already-set marker: the revoked branch must
/// win without touching generation/revision or the clock.
fn marked(marker: i64) -> Vec<(Field, BindVal)> {
    vec![
        (Generation, BindVal::Blob(vec![0; 7])),
        (Revision, BindVal::Blob(vec![0; 9])),
        (RevokedAt, BindVal::Int(marker)),
    ]
}

pub(super) fn common_cases() -> [Case; 16] {
    [
        c("no_key", EmptyKeys, Some(1001), vec![], Mutated(1001)),
        c("wrong_epoch", WrongEpoch, Some(1001), vec![], Mutated(1001)),
        c(
            "wrong_fp",
            WrongFingerprint,
            Some(1001),
            vec![],
            Mutated(1001),
        ),
        c("expired", Normal, Some(90000), vec![], Mutated(90000)),
        c("earlier_clock", Normal, Some(999), vec![], Mutated(999)),
        c(
            "bad_pid_utf8",
            Normal,
            Some(1001),
            vec![(PrincipalId, BindVal::Blob(vec![0xff, 0x80]))],
            Mutated(1001),
        ),
        c(
            "huge_pid",
            Normal,
            Some(1001),
            vec![(PrincipalId, BindVal::Blob(vec![0; 8194]))],
            Mutated(1001),
        ),
        c(
            "empty_snapshot",
            Normal,
            Some(1001),
            vec![(Snapshot, BindVal::Blob(Vec::new()))],
            Mutated(1001),
        ),
        c(
            "huge_snapshot",
            Normal,
            Some(1001),
            vec![(Snapshot, BindVal::Blob(vec![0; 262_255]))],
            Mutated(1001),
        ),
        c(
            "created_negative",
            Normal,
            Some(1001),
            vec![(CreatedAt, BindVal::Int(-1))],
            Mutated(1001),
        ),
        c(
            "bad_generation",
            Normal,
            Some(1001),
            vec![(Generation, BindVal::Blob(vec![0; 7]))],
            Unavailable,
        ),
        c(
            "bad_revision",
            Normal,
            Some(1001),
            vec![(Revision, BindVal::Blob(vec![0; 9]))],
            Unavailable,
        ),
        c("clock_failure", Normal, N, vec![], Unavailable),
        c("negative_clock", Normal, Some(-1), vec![], Unavailable),
        c("marked_negative", Normal, N, marked(-1), Noop),
        c("marked_future", Normal, N, marked(5000), Noop),
    ]
}

pub(super) fn sqlite_extra_cases() -> [Case; 2] {
    [
        c(
            "generation_text",
            Normal,
            Some(1001),
            vec![(Generation, BindVal::Text("notablob".to_owned()))],
            Unavailable,
        ),
        c(
            "revision_text",
            Normal,
            Some(1001),
            vec![(Revision, BindVal::Text("notablob".to_owned()))],
            Unavailable,
        ),
    ]
}
