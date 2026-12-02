//! Kuma's passive state/projection domain, hosted by Lolth.
//!
//! This module contains pure 10-bucket Bagua/Sancai projection rules and request
//! contracts. It does not poll, schedule, register clients, access databases, or
//! perform filesystem/network I/O. Lolth invokes it (or its future adapter) only
//! in response to an explicit project request.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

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

    /// Register filters select only emit-eligible Bagua buckets, never 0 or 9.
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

/// Count requested status data. This pure function performs no polling or writes.
pub fn status_counts(observations: &[Observation]) -> RegisterCounts {
    let mut by_register = BTreeMap::new();
    let mut by_axis = BTreeMap::new();
    for observation in observations {
        *by_register.entry(observation.register).or_insert(0) += 1;
        *by_axis.entry(observation.axis).or_insert(0) += 1;
    }
    RegisterCounts { by_register, by_axis }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectionResult {
    pub vector_id: String,
    pub inner_xyz: Option<[f64; 3]>,
    pub outer_heat_xyz: Option<[f64; 3]>,
    pub bucket: Register,
    pub reason: String,
    pub inner_yao: Option<[u8; 3]>,
    pub outer_yao: Option<[u8; 3]>,
    pub inner_reg: Option<Register>,
    pub outer_reg: Option<Register>,
    pub hex_code: Option<u8>,
    /// `HEX=SSoT`: stable textual representation of outer/inner trigrams.
    pub hex_key: Option<String>,
}

const BAGUA_NAMES: [&str; 9] = ["UNEVALUATED", "KUN", "GEN", "KAN", "XUN", "ZHEN", "LI", "DUI", "QIAN"];

fn valid_unit_float(value: f64) -> bool {
    value.is_finite() && (0.0..=1.0).contains(&value)
}

fn to_yao_triple(xyz: [f64; 3], y_dampen: f64, threshold: f64) -> [u8; 3] {
    let y_eff = (xyz[1] * y_dampen).clamp(0.0, 1.0);
    [
        u8::from(xyz[0] >= threshold),
        u8::from(y_eff >= threshold),
        u8::from(xyz[2] >= threshold),
    ]
}

fn bits_to_int(bits: [u8; 3]) -> u8 {
    (bits[0] << 2) | (bits[1] << 1) | bits[2]
}

fn bits_to_register(bits: [u8; 3]) -> Register {
    // The bit tuple is produced internally and therefore consists only of 0/1.
    Register::from_u8(bits_to_int(bits) + 1).expect("three binary yao bits map to Bagua 1..=8")
}

/// Project inner XYZ plus outer heat XYZ into the ten-bucket state model.
///
/// The bucket is the inner Bagua register. Outer heat is retained independently
/// and contributes to the 6-bit hexagram code/key. Invalid, skipped, and total
/// zero-energy vectors map to register 9, matching the supplied projection rule.
pub fn project_10bucket(
    vector_id: impl Into<String>,
    inner_xyz: Option<[f64; 3]>,
    outer_heat_xyz: Option<[f64; 3]>,
    y_dampen: f64,
    threshold: f64,
    evaluated: bool,
) -> ProjectionResult {
    let mut result = ProjectionResult {
        vector_id: vector_id.into(),
        inner_xyz,
        outer_heat_xyz,
        bucket: Register::Pending,
        reason: "unevaluated".into(),
        inner_yao: None,
        outer_yao: None,
        inner_reg: None,
        outer_reg: None,
        hex_code: None,
        hex_key: None,
    };

    if !evaluated {
        result.bucket = Register::IneffableOrFailure;
        result.reason = "untested_or_skipped".into();
        return result;
    }
    let Some(inner) = inner_xyz else {
        result.bucket = Register::IneffableOrFailure;
        result.reason = "fail:invalid_inner_xyz".into();
        return result;
    };
    if !inner.into_iter().all(valid_unit_float) {
        result.bucket = Register::IneffableOrFailure;
        result.reason = "fail:invalid_inner_xyz".into();
        return result;
    }

    let outer = outer_heat_xyz.unwrap_or([0.0, 0.0, 0.0]);
    if !outer.into_iter().all(valid_unit_float) {
        result.bucket = Register::IneffableOrFailure;
        result.reason = "fail:invalid_outer_heat_xyz".into();
        return result;
    }

    if inner.iter().sum::<f64>() == 0.0 && outer.iter().sum::<f64>() == 0.0 {
        result.bucket = Register::IneffableOrFailure;
        result.reason = "ineffable:zero_energy_all_axes".into();
        return result;
    }

    let inner_bits = to_yao_triple(inner, y_dampen, threshold);
    let outer_bits = to_yao_triple(outer, y_dampen, threshold);
    let inner_reg = bits_to_register(inner_bits);
    let outer_reg = bits_to_register(outer_bits);
    let hex_code = (bits_to_int(outer_bits) << 3) | bits_to_int(inner_bits);

    result.bucket = inner_reg;
    result.reason = format!("ok:reg={}({})", BAGUA_NAMES[inner_reg as usize], inner_reg as u8);
    result.inner_yao = Some(inner_bits);
    result.outer_yao = Some(outer_bits);
    result.inner_reg = Some(inner_reg);
    result.outer_reg = Some(outer_reg);
    result.hex_code = Some(hex_code);
    result.hex_key = Some(format!(
        "0x{hex_code:02x}[o:{}/i:{}]",
        BAGUA_NAMES[outer_reg as usize], BAGUA_NAMES[inner_reg as usize]
    ));
    result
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

impl fmt::Display for ContractError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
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

/// Optional seam for a domain-specific policy. Policy failure is bucket 9; a
/// returned value outside 1..=8 is a contract error, not silently coerced.
pub trait ProjectionPolicy {
    fn assign_bagua_register(&self, observation: &Observation) -> Result<u8, ()>;
}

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
    fn register_range_and_emit_filter_are_distinct() {
        for n in 0..=9 { assert_eq!(Register::from_u8(n).unwrap() as u8, n); }
        assert!(Register::parse_emit_filter(1).is_ok());
        assert!(Register::parse_emit_filter(8).is_ok());
        for n in [0, 9, 10, 255] { assert!(Register::parse_emit_filter(n).is_err()); }
    }

    #[test]
    fn projection_uses_inner_bagua_and_outer_heat_in_hex_key() {
        let result = project_10bucket("v1", Some([0.7, 0.0, 0.7]), Some([0.0, 0.0, 0.0]), 0.25, 0.5, true);
        assert_eq!(result.bucket, Register::Bagua6); // (1,0,1) => LI
        assert_eq!(result.inner_yao, Some([1, 0, 1]));
        assert_eq!(result.outer_yao, Some([0, 0, 0]));
        assert_eq!(result.outer_reg, Some(Register::Bagua1));
        assert_eq!(result.hex_code, Some(0b000_101));
        assert_eq!(result.hex_key.as_deref(), Some("0x05[o:KUN/i:LI]"));
    }

    #[test]
    fn projection_y_dampening_is_applied_before_threshold() {
        let result = project_10bucket("y", Some([0.0, 1.0, 0.0]), None, 0.25, 0.5, true);
        assert_eq!(result.bucket, Register::Bagua1);
        let undampened = project_10bucket("y", Some([0.0, 1.0, 0.0]), None, 1.0, 0.5, true);
        assert_eq!(undampened.bucket, Register::Bagua3);
    }

    #[test]
    fn unevaluated_invalid_and_degenerate_values_map_to_nine() {
        assert_eq!(project_10bucket("skip", Some([0.2, 0.2, 0.2]), None, 0.25, 0.5, false).bucket, Register::IneffableOrFailure);
        assert_eq!(project_10bucket("missing", None, None, 0.25, 0.5, true).reason, "fail:invalid_inner_xyz");
        assert_eq!(project_10bucket("bad", Some([f64::NAN, 0.0, 0.0]), None, 0.25, 0.5, true).bucket, Register::IneffableOrFailure);
        assert_eq!(project_10bucket("bad-outer", Some([0.2, 0.2, 0.2]), Some([0.0, f64::INFINITY, 0.0]), 0.25, 0.5, true).reason, "fail:invalid_outer_heat_xyz");
        assert_eq!(project_10bucket("zero", Some([0.0; 3]), None, 0.25, 0.5, true).reason, "ineffable:zero_energy_all_axes");
    }

    #[test]
    fn requested_projection_changes_pending_only_and_failure_maps_to_nine() {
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
    fn emit_excludes_pending_and_ineffable_and_validates_filters() {
        let rows = vec![observation(1, 0, Axis::X), observation(2, 9, Axis::X), observation(3, 8, Axis::X), observation(4, 7, Axis::Y)];
        let eligible = eligible_for_emit(&rows, 5, None, None).unwrap();
        assert_eq!(eligible.iter().map(|o| o.obs_id).collect::<Vec<_>>(), vec![3, 4]);
        assert!(eligible_for_emit(&rows, 0, None, None).is_err());
        assert!(eligible_for_emit(&rows, 5, Some(9), None).is_err());
    }

    #[test]
    fn precursor_ids_are_lowercase_hyphenated() {
        assert!(valid_precursor_id("gothic-occult-witchcraft"));
        assert!(valid_precursor_id("zin"));
        assert!(!valid_precursor_id("bad_id"));
        assert!(!valid_precursor_id("-bad"));
        assert!(!valid_precursor_id("bad-"));
        assert!(!valid_precursor_id("Upper"));
    }
}
