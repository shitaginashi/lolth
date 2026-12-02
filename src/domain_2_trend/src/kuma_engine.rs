//! Migrated Kuma trend/projection core for Lolth.
//!
//! This is the deterministic, in-memory portion of Kuma's Bear Mode FSM. It is
//! deliberately pure: it reads no databases or files and performs no network I/O.
//! The current algorithm is still a prototype (heuristic vectors and thresholds),
//! not the planned 10-bucket register or full Bagua/Sancai projection.

#[derive(Debug, Clone, PartialEq)]
pub struct StagedCandidate {
    pub sample_uid: String,
    pub surf: String,
    pub seed_id: String,
    pub x_myth: String,
    pub y_trns: String,
    pub z_tool: String,
    pub id_ref: String,
    pub title: String,
    pub raw_body: Option<String>,
    pub score: f32,
    pub credit_uri: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CandidateVector {
    pub sample_uid: String,
    pub surf: String,
    pub seed_id: String,
    pub x_myth: String,
    pub y_trns: String,
    pub z_tool: String,
    pub id_ref: String,
    pub vector: Vec<f32>,
    pub magnitude: f32,
    pub credit_uri: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CubeThresholds {
    pub mythos_min_distance: f32,
    pub transport_min_distance: f32,
    pub tooling_min_distance: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SweepReport {
    pub run_id: String,
    pub hexagram_code: String,
    pub trend_velocity: f32,
    pub qualified_count: usize,
    pub ranked_candidates: Vec<CandidateVector>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum WuxingState {
    Wuji,
    WoodIngested { run_id: String, candidates: Vec<StagedCandidate> },
    FireEmbedded { run_id: String, candidates: Vec<CandidateVector> },
    EarthFiltered { run_id: String, candidates: Vec<CandidateVector> },
    MetalMutated { run_id: String, report: SweepReport },
    WaterPersisted { run_id: String, processed_count: usize },
}

pub struct BearEngine {
    pub state: WuxingState,
    pub thresholds: CubeThresholds,
}

impl BearEngine {
    pub fn new(thresholds: CubeThresholds) -> Self {
        Self { state: WuxingState::Wuji, thresholds }
    }

    /// Run one complete in-memory trend pass. Persistence is intentionally left to
    /// Lolth's I/O adapter so the analytical core remains independently testable.
    pub fn execute_sweep(&mut self, run_id: &str, candidates: Vec<StagedCandidate>) -> Result<SweepReport, &'static str> {
        if !matches!(self.state, WuxingState::Wuji) {
            return Err("engine must be in Wují (idle) state to execute a sweep");
        }
        self.state = WuxingState::WoodIngested { run_id: run_id.to_owned(), candidates };
        let staged = match std::mem::replace(&mut self.state, WuxingState::Wuji) {
            WuxingState::WoodIngested { candidates, .. } => candidates,
            _ => unreachable!(),
        };
        if staged.is_empty() {
            return Ok(SweepReport { run_id: run_id.to_owned(), hexagram_code: "Wuji".into(), trend_velocity: 0.0, qualified_count: 0, ranked_candidates: Vec::new() });
        }

        let embedded = embed_candidates(&staged);
        self.state = WuxingState::FireEmbedded { run_id: run_id.to_owned(), candidates: embedded.clone() };
        let qualified = filter_3d_cube(&embedded, &self.thresholds);
        self.state = WuxingState::EarthFiltered { run_id: run_id.to_owned(), candidates: qualified.clone() };
        let report = project_gua(run_id, qualified);
        self.state = WuxingState::MetalMutated { run_id: run_id.to_owned(), report: report.clone() };
        self.state = WuxingState::WaterPersisted { run_id: run_id.to_owned(), processed_count: report.qualified_count };
        self.state = WuxingState::Wuji;
        Ok(report)
    }
}

fn embed_candidates(candidates: &[StagedCandidate]) -> Vec<CandidateVector> {
    candidates.iter().map(|candidate| {
        // These are Kuma's original placeholder heuristics, retained for parity.
        let x = if candidate.x_myth.is_empty() { 0.2 } else { 0.85 };
        let y = match candidate.surf.as_str() { "MA" | "BS" => 0.78, "RSS" => 0.65, _ => 0.35 };
        let z = (0.3 + candidate.score.max(0.0) * 0.15).min(1.5);
        let vector = vec![x, y, z];
        let magnitude = vector.iter().map(|v| v * v).sum::<f32>().sqrt();
        CandidateVector {
            sample_uid: candidate.sample_uid.clone(), surf: candidate.surf.clone(),
            seed_id: candidate.seed_id.clone(), x_myth: candidate.x_myth.clone(),
            y_trns: candidate.y_trns.clone(), z_tool: candidate.z_tool.clone(),
            id_ref: candidate.id_ref.clone(), vector, magnitude,
            credit_uri: candidate.credit_uri.clone(),
        }
    }).collect()
}

fn filter_3d_cube(batch: &[CandidateVector], thresholds: &CubeThresholds) -> Vec<CandidateVector> {
    let mut ranked: Vec<_> = batch.iter().filter(|candidate| {
        let threshold = match candidate.surf.as_str() {
            "MA" | "BS" => thresholds.transport_min_distance,
            "RSS" => thresholds.tooling_min_distance,
            _ => thresholds.mythos_min_distance,
        };
        candidate.magnitude >= threshold
    }).cloned().collect();
    ranked.sort_by(|a, b| b.magnitude.partial_cmp(&a.magnitude).unwrap_or(std::cmp::Ordering::Equal));
    ranked
}

fn project_gua(run_id: &str, ranked_candidates: Vec<CandidateVector>) -> SweepReport {
    let velocity = if ranked_candidates.is_empty() { 0.0 } else {
        ranked_candidates.iter().map(|candidate| candidate.magnitude).sum::<f32>() / ranked_candidates.len() as f32
    };
    let hexagram_code = if velocity >= 1.15 { "Gua_01_Qian" } else if velocity >= 0.85 { "Gua_29_Kan" } else { "Gua_52_Gen" };
    SweepReport { run_id: run_id.to_owned(), hexagram_code: hexagram_code.into(), trend_velocity: velocity, qualified_count: ranked_candidates.len(), ranked_candidates }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine() -> BearEngine {
        BearEngine::new(CubeThresholds { mythos_min_distance: 0.4, transport_min_distance: 0.4, tooling_min_distance: 0.4 })
    }

    fn candidate(surf: &str) -> StagedCandidate {
        StagedCandidate { sample_uid: "obs-1".into(), surf: surf.into(), seed_id: "seed-1".into(), x_myth: "mythos".into(), y_trns: "transport".into(), z_tool: "tool".into(), id_ref: "ref".into(), title: "sample".into(), raw_body: None, score: 1.0, credit_uri: "https://example.invalid/".into() }
    }

    #[test]
    fn empty_sweep_reports_wuji_and_returns_idle() {
        let mut engine = engine();
        let report = engine.execute_sweep("empty", vec![]).unwrap();
        assert_eq!(report.hexagram_code, "Wuji");
        assert_eq!(engine.state, WuxingState::Wuji);
    }

    #[test]
    fn sweep_ranks_candidates_and_emits_gua_projection() {
        let mut engine = engine();
        let report = engine.execute_sweep("run-1", vec![candidate("BS"), candidate("RSS")]).unwrap();
        assert_eq!(report.run_id, "run-1");
        assert_eq!(report.qualified_count, 2);
        assert!(report.ranked_candidates[0].magnitude >= report.ranked_candidates[1].magnitude);
        assert_ne!(report.hexagram_code, "Wuji");
        assert_eq!(engine.state, WuxingState::Wuji);
    }
}
