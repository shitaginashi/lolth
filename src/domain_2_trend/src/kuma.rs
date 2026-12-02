//! Kuma state/projection domain migrated into Lolth as pure, testable logic.
//!
//! Database and filesystem adapters are intentionally outside this module. The
//! source schema and Bagua scoring rules must be supplied by the owning contracts;
//! this module enforces register, axis, transition, batching, and manifest rules.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[repr(u8)]
pub enum Register {
    Pending = 0,
    Bagua1 = 1,
    Bagua2 = 2,
    Bagua3 = 3,
    Bagua4 = 4,
    Bagua5 = 5,
    Bagua6 = 6,
    Bagua7 = 7,
    Bagua8 = 8,
    IneffableOrFailure = 9,
}

impl Register {
    pub fn from_u8(value: u8) -> Result<Self, ContractError> {
        match value {
            0 => Ok(Self::Pending), 1 => Ok(Self::Bagua1), 2 => Ok(Self::Bagua2),
            3 => Ok(Self::Bagua3), 4 => Ok(Self::Bagua4), 5 => Ok(Self::Bagua5),
            6 => Ok(Self::Bagua6), 7 => Ok(Self::Bagua7), 8 => Ok(Self::Bagua8),
            9 => Ok(Self::IneffableOrFailure),
            _ => Err(ContractError::InvalidRegister(value)),
        }
    }

    /// The optional CLI register filter is intentionally narrower than the
    /// observation-state range: only Bagua buckets 1–8 can be emitted.
    pub fn parse_emit_filter(value: u8) -> Result<Self, ContractError> {
        match value {
            1..=8 => Self::from_u8(value),
            _ => Err(ContractError::InvalidEmitRegister(value)),
        }
    }

    pub fn is_emit_eligible(self) -> bool {
        matches!(self, Self::Bagua1 | Self::Bagua2 | Self::Bagua3 | Self::Bagua4 | Self::Bagua5 | Self::Bagua6 | Self::Bagua7 | Self::Bagua8)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Axis { X, Y, Z }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Observation {
    pub obs_id: i64,
    pub register: Register,
    pub axis: Axis,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisterCounts {
    pub by_register: BTreeMap<Register, usize>,
    pub by_axis: BTreeMap<Axis, usize>,
}

pub fn status_counts(observations: &[Observation]) -> RegisterCounts {
    let mut by_register = BTreeMap::new();
    let mut by_axis = BTreeMap::new();
    for observation in observations {
        *by_register.entry(observation.register).or_insert(0) += 1;
        *by_axis.entry(observation.axis).or_insert(0) += 1;
    }
    RegisterCounts { by_register, by_axis }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtifactManifest {
    pub precursor_id: String,
    pub filename: String,
    pub path: String,
    pub sha256: String,
    pub register: u8,
    pub axis: Axis,
    pub source_obs_ids: Vec<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmitManifest {
    pub manifest_version: String,
    pub command: String,
    pub dry_run: bool,
    pub timestamp_utc: String,
    pub db_state: DbState,
    pub artifacts: Vec<ArtifactManifest>,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DbState {
    pub pending_before: usize,
    pub pending_after: usize,
    pub projected_available: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContractError {
    InvalidRegister(u8),
    InvalidEmitRegister(u8),
    InvalidLimit,
    InvalidPrecursorId,
    PolicyReturnedInvalidRegister(u8),
}

impl std::fmt::Display for ContractError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidRegister(n) => write!(f, "register must be in 0..=9, got {n}"),
            Self::InvalidEmitRegister(n) => write!(f, "emit register filter must be in 1..=8, got {n}"),
            Self::InvalidLimit => write!(f, "limit must be greater than zero"),
            Self::InvalidPrecursorId => write!(f, "precursor ID must match ^[a-z0-9]+(?:-[a-z0-9]+)*$"),
            Self::PolicyReturnedInvalidRegister(n) => write!(f, "projection policy returned illegal Bagua register {n}"),
        }
    }
}

impl std::error::Error for ContractError {}

/// The Bagua scoring/projection policy is injected: Lolth must not fabricate
/// the user's domain formulas. A policy error maps to register 9, as specified.
pub trait ProjectionPolicy {
    fn assign_bagua_register(&self, observation: &Observation) -> Result<u8, ()>;
}

/// Apply the projection decision to pending register-0 rows in memory. A real DB
/// adapter must persist these changes transactionally and maintain its own schema.
pub fn project_pending<P: ProjectionPolicy>(
    observations: &mut [Observation],
    policy: &P,
    axis_filter: Option<Axis>,
) -> Result<usize, ContractError> {
    let mut projected = 0;
    for observation in observations.iter_mut().filter(|o| o.register == Register::Pending && axis_filter.map_or(true, |axis| o.axis == axis)) {
        observation.register = match policy.assign_bagua_register(observation) {
            Ok(value @ 1..=8) => Register::from_u8(value)?,
            Ok(value) => return Err(ContractError::PolicyReturnedInvalidRegister(value)),
            Err(()) => Register::IneffableOrFailure,
        };
        projected += 1;
    }
    Ok(projected)
}

/// Select only projected Bagua rows for emit. Register 0 and 9 are never emitted.
pub fn eligible_for_emit<'a>(
    observations: &'a [Observation],
    limit: usize,
    register_filter: Option<u8>,
    axis_filter: Option<Axis>,
) -> Result<Vec<&'a Observation>, ContractError> {
    if limit == 0 { return Err(ContractError::InvalidLimit); }
    let selected_register = register_filter.map(Register::parse_emit_filter).transpose()?;
    Ok(observations.iter().filter(|o| {
        o.register.is_emit_eligible()
            && selected_register.map_or(true, |r| o.register == r)
            && axis_filter.map_or(true, |axis| o.axis == axis)
    }).take(limit).collect())
}

pub fn valid_precursor_id(value: &str) -> bool {
    !value.is_empty()
        && value.split('-').all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FixedPolicy(u8);
    impl ProjectionPolicy for FixedPolicy {
        fn assign_bagua_register(&self, _: &Observation) -> Result<u8, ()> { Ok(self.0) }
    }

    fn observation(id: i64, register: u8, axis: Axis) -> Observation {
        Observation { obs_id: id, register: Register::from_u8(register).unwrap(), axis }
    }

    #[test]
    fn all_state_buckets_are_valid_but_only_bagua_can_be_emit_filter() {
        for n in 0..=9 { assert_eq!(Register::from_u8(n).unwrap() as u8, n); }
        assert!(Register::parse_emit_filter(1).is_ok());
        assert!(Register::parse_emit_filter(8).is_ok());
        for n in [0, 9, 10, 255] { assert!(Register::parse_emit_filter(n).is_err()); }
    }

    #[test]
    fn projection_only_changes_pending_rows_and_maps_policy_failure_to_nine() {
        let mut rows = vec![observation(1, 0, Axis::X), observation(2, 0, Axis::Y), observation(3, 4, Axis::X)];
        assert_eq!(project_pending(&mut rows, &FixedPolicy(8), Some(Axis::X)).unwrap(), 1);
        assert_eq!(rows[0].register, Register::Bagua8);
        assert_eq!(rows[1].register, Register::Pending);
        assert_eq!(rows[2].register, Register::Bagua4);
        struct Failed;
        impl ProjectionPolicy for Failed { fn assign_bagua_register(&self, _: &Observation) -> Result<u8, ()> { Err(()) } }
        assert_eq!(project_pending(&mut rows, &Failed, None).unwrap(), 1);
        assert_eq!(rows[1].register, Register::IneffableOrFailure);
    }

    #[test]
    fn emit_filter_excludes_pending_and_ineffable_rows() {
        let rows = vec![observation(1, 0, Axis::X), observation(2, 9, Axis::X), observation(3, 8, Axis::X), observation(4, 7, Axis::Y)];
        let eligible = eligible_for_emit(&rows, 5, None, None).unwrap();
        assert_eq!(eligible.iter().map(|o| o.obs_id).collect::<Vec<_>>(), vec![3, 4]);
        assert!(eligible_for_emit(&rows, 5, Some(9), None).is_err());
    }

    #[test]
    fn precursor_ids_are_lowercase_hyphenated_and_never_underscored() {
        assert!(valid_precursor_id("gothic-occult-witchcraft"));
        assert!(valid_precursor_id("zin"));
        assert!(!valid_precursor_id("bad_id"));
        assert!(!valid_precursor_id("-bad"));
        assert!(!valid_precursor_id("bad-"));
        assert!(!valid_precursor_id("Upper"));
    }
}
