use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MuscleGroup {
    Chest,
    Lats,
    UpperBack,
    Traps,
    LowerBack,
    FrontDelts,
    SideDelts,
    RearDelts,
    Biceps,
    Triceps,
    Forearms,
    Abs,
    Quads,
    Hamstrings,
    Glutes,
    Calves,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct VolumeLandmarks {
    pub mev: f64,
    pub mav_low: f64,
    pub mav_high: f64,
    pub mrv: f64,
}

impl MuscleGroup {
    pub const ALL: [MuscleGroup; 16] = [
        Self::Chest,
        Self::Lats,
        Self::UpperBack,
        Self::Traps,
        Self::LowerBack,
        Self::FrontDelts,
        Self::SideDelts,
        Self::RearDelts,
        Self::Biceps,
        Self::Triceps,
        Self::Forearms,
        Self::Abs,
        Self::Quads,
        Self::Hamstrings,
        Self::Glutes,
        Self::Calves,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Chest => "chest",
            Self::Lats => "lats",
            Self::UpperBack => "upper_back",
            Self::Traps => "traps",
            Self::LowerBack => "lower_back",
            Self::FrontDelts => "front_delts",
            Self::SideDelts => "side_delts",
            Self::RearDelts => "rear_delts",
            Self::Biceps => "biceps",
            Self::Triceps => "triceps",
            Self::Forearms => "forearms",
            Self::Abs => "abs",
            Self::Quads => "quads",
            Self::Hamstrings => "hamstrings",
            Self::Glutes => "glutes",
            Self::Calves => "calves",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Chest => "Chest",
            Self::Lats => "Lats",
            Self::UpperBack => "Upper Back",
            Self::Traps => "Traps",
            Self::LowerBack => "Lower Back",
            Self::FrontDelts => "Front Delts",
            Self::SideDelts => "Side Delts",
            Self::RearDelts => "Rear Delts",
            Self::Biceps => "Biceps",
            Self::Triceps => "Triceps",
            Self::Forearms => "Forearms",
            Self::Abs => "Abs",
            Self::Quads => "Quads",
            Self::Hamstrings => "Hamstrings",
            Self::Glutes => "Glutes",
            Self::Calves => "Calves",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "chest" => Some(Self::Chest),
            "lats" => Some(Self::Lats),
            "upper_back" => Some(Self::UpperBack),
            "traps" => Some(Self::Traps),
            "lower_back" => Some(Self::LowerBack),
            "front_delts" => Some(Self::FrontDelts),
            "side_delts" => Some(Self::SideDelts),
            "rear_delts" => Some(Self::RearDelts),
            "biceps" => Some(Self::Biceps),
            "triceps" => Some(Self::Triceps),
            "forearms" => Some(Self::Forearms),
            "abs" => Some(Self::Abs),
            "quads" => Some(Self::Quads),
            "hamstrings" => Some(Self::Hamstrings),
            "glutes" => Some(Self::Glutes),
            "calves" => Some(Self::Calves),
            _ => None,
        }
    }

    pub fn landmarks(self) -> VolumeLandmarks {
        // SCIENCE: Renaissance Periodization (Israetel) default weekly hypertrophy MEV/MAV/MRV set landmarks.
        let (mev, mav_low, mav_high, mrv) = match self {
            Self::Chest => (10.0, 12.0, 20.0, 22.0),
            Self::Lats => (8.0, 12.0, 18.0, 22.0),
            Self::UpperBack => (8.0, 14.0, 22.0, 25.0),
            Self::Traps => (0.0, 12.0, 20.0, 26.0),
            Self::LowerBack => (0.0, 4.0, 10.0, 14.0),
            Self::FrontDelts => (0.0, 6.0, 8.0, 12.0),
            Self::SideDelts => (8.0, 16.0, 22.0, 26.0),
            Self::RearDelts => (6.0, 8.0, 17.0, 26.0),
            Self::Biceps => (8.0, 14.0, 20.0, 26.0),
            Self::Triceps => (6.0, 10.0, 14.0, 18.0),
            Self::Forearms => (2.0, 4.0, 12.0, 18.0),
            Self::Abs => (0.0, 16.0, 20.0, 25.0),
            Self::Quads => (8.0, 12.0, 18.0, 20.0),
            Self::Hamstrings => (6.0, 10.0, 16.0, 20.0),
            Self::Glutes => (0.0, 4.0, 12.0, 16.0),
            Self::Calves => (8.0, 12.0, 16.0, 20.0),
        };
        VolumeLandmarks {
            mev,
            mav_low,
            mav_high,
            mrv,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Equipment {
    Barbell,
    Dumbbell,
    Machine,
    Cable,
    Bodyweight,
    Kettlebell,
    Band,
    Other,
}

impl Equipment {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Barbell => "barbell",
            Self::Dumbbell => "dumbbell",
            Self::Machine => "machine",
            Self::Cable => "cable",
            Self::Bodyweight => "bodyweight",
            Self::Kettlebell => "kettlebell",
            Self::Band => "band",
            Self::Other => "other",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Barbell => "Barbell",
            Self::Dumbbell => "Dumbbell",
            Self::Machine => "Machine",
            Self::Cable => "Cable",
            Self::Bodyweight => "Bodyweight",
            Self::Kettlebell => "Kettlebell",
            Self::Band => "Band",
            Self::Other => "Other",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "barbell" => Some(Self::Barbell),
            "dumbbell" => Some(Self::Dumbbell),
            "machine" => Some(Self::Machine),
            "cable" => Some(Self::Cable),
            "bodyweight" => Some(Self::Bodyweight),
            "kettlebell" => Some(Self::Kettlebell),
            "band" => Some(Self::Band),
            "other" => Some(Self::Other),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MovementPattern {
    Push,
    Pull,
    Squat,
    Hinge,
    Lunge,
    Carry,
    Core,
    Isolation,
}

impl MovementPattern {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Push => "push",
            Self::Pull => "pull",
            Self::Squat => "squat",
            Self::Hinge => "hinge",
            Self::Lunge => "lunge",
            Self::Carry => "carry",
            Self::Core => "core",
            Self::Isolation => "isolation",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Push => "Push",
            Self::Pull => "Pull",
            Self::Squat => "Squat",
            Self::Hinge => "Hinge",
            Self::Lunge => "Lunge",
            Self::Carry => "Carry",
            Self::Core => "Core",
            Self::Isolation => "Isolation",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "push" => Some(Self::Push),
            "pull" => Some(Self::Pull),
            "squat" => Some(Self::Squat),
            "hinge" => Some(Self::Hinge),
            "lunge" => Some(Self::Lunge),
            "carry" => Some(Self::Carry),
            "core" => Some(Self::Core),
            "isolation" => Some(Self::Isolation),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SetType {
    Warmup,
    Working,
    Drop,
    Failure,
}

impl SetType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Warmup => "warmup",
            Self::Working => "working",
            Self::Drop => "drop",
            Self::Failure => "failure",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "warmup" => Some(Self::Warmup),
            "working" => Some(Self::Working),
            "drop" => Some(Self::Drop),
            "failure" => Some(Self::Failure),
            _ => None,
        }
    }

    pub fn counts_as_effective(self) -> bool {
        !matches!(self, Self::Warmup)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VolumeZone {
    Untrained,
    BelowMev,
    MevToMav,
    OptimalMav,
    HighApproachingMrv,
    AboveMrv,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoadBasis {
    #[default]
    Total,
    PerSide,
    PerHand,
    BodyweightAdded,
}

impl LoadBasis {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Total => "total",
            Self::PerSide => "per_side",
            Self::PerHand => "per_hand",
            Self::BodyweightAdded => "bodyweight_added",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Total => "Total KG",
            Self::PerSide => "KG / side",
            Self::PerHand => "KG / hand",
            Self::BodyweightAdded => "+Added KG",
        }
    }

    pub fn tonnage_multiplier(self) -> f64 {
        match self {
            Self::Total | Self::BodyweightAdded => 1.0,
            Self::PerSide | Self::PerHand => 2.0,
        }
    }

    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "per_side" => Self::PerSide,
            "per_hand" => Self::PerHand,
            "bodyweight_added" => Self::BodyweightAdded,
            _ => Self::Total,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Exercise {
    pub id: String,
    pub name: String,
    pub equipment: Equipment,
    pub movement_pattern: MovementPattern,
    pub primary_muscles: Vec<MuscleGroup>,
    pub secondary_muscles: Vec<MuscleGroup>,
    pub is_bodyweight: bool,
    pub bw_multiplier: f64,
    pub muscular_load_factor: f64,
    pub aliases: Vec<String>,
    pub is_custom: bool,
    #[serde(default)]
    pub load_basis: LoadBasis,
    #[serde(default)]
    pub setup_cue: String,
    #[serde(default)]
    pub image_urls: Vec<String>,
}

impl Exercise {
    pub fn validate(&self) -> Result<(), String> {
        let name = self.name.trim();
        if name.is_empty() || name.chars().count() > 100 {
            return Err("name must be non-empty and at most 100 characters".to_string());
        }
        if self.primary_muscles.is_empty() {
            return Err("primary_muscles must not be empty".to_string());
        }
        let mut seen_primary = HashSet::with_capacity(self.primary_muscles.len());
        for &m in &self.primary_muscles {
            if !seen_primary.insert(m) {
                return Err(format!(
                    "duplicate muscle {} in primary_muscles",
                    m.as_str()
                ));
            }
        }
        let mut seen_secondary = HashSet::with_capacity(self.secondary_muscles.len());
        for &m in &self.secondary_muscles {
            if seen_primary.contains(&m) {
                return Err(format!(
                    "muscle {} cannot appear in both primary_muscles and secondary_muscles",
                    m.as_str()
                ));
            }
            if !seen_secondary.insert(m) {
                return Err(format!(
                    "duplicate muscle {} in secondary_muscles",
                    m.as_str()
                ));
            }
        }
        if !self.bw_multiplier.is_finite() || !(0.0..=1.2).contains(&self.bw_multiplier) {
            return Err("bw_multiplier must be between 0.0 and 1.2".to_string());
        }
        if !self.muscular_load_factor.is_finite()
            || !(0.2..=2.0).contains(&self.muscular_load_factor)
        {
            return Err("muscular_load_factor must be between 0.2 and 2.0".to_string());
        }
        if self.aliases.len() > 12 {
            return Err("aliases must contain at most 12 entries".to_string());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StrengthSetInput {
    pub exercise_id: String,
    pub exercise_order: u32,
    pub set_order: u32,
    pub set_type: SetType,
    pub weight_kg: f64,
    pub reps: u32,
    pub rir: Option<u8>,
    pub rest_seconds: Option<u32>,
    pub completed: bool,
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StrengthSet {
    pub id: i64,
    pub session_id: String,
    pub exercise_id: String,
    pub exercise_order: u32,
    pub set_order: u32,
    pub set_type: SetType,
    pub weight_kg: f64,
    pub reps: u32,
    pub rir: Option<u8>,
    pub rest_seconds: Option<u32>,
    pub completed: bool,
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StrengthSessionInput {
    pub date: String,
    pub title: String,
    pub mi_sport_record_id: Option<String>,
    pub duration_min: Option<u32>,
    pub session_rpe: Option<u8>,
    pub notes: String,
    pub sets: Vec<StrengthSetInput>,
}

impl StrengthSessionInput {
    pub fn validate(&self) -> Result<(), String> {
        if NaiveDate::parse_from_str(&self.date, "%Y-%m-%d").is_err() {
            return Err("date must be YYYY-MM-DD".to_string());
        }
        let title = self.title.trim();
        if title.is_empty() || title.chars().count() > 120 {
            return Err("title must be non-empty and at most 120 characters".to_string());
        }
        if let Some(dur) = self.duration_min
            && dur > 600
        {
            return Err("duration_min must be <= 600".to_string());
        }
        if let Some(rpe) = self.session_rpe
            && !(1..=10).contains(&rpe)
        {
            return Err("session_rpe must be between 1 and 10".to_string());
        }
        if self.notes.chars().count() > 1000 {
            return Err("notes must be at most 1000 characters".to_string());
        }
        if self.sets.len() > 200 {
            return Err("sets must contain at most 200 entries".to_string());
        }
        for (idx, set) in self.sets.iter().enumerate() {
            if set.exercise_id.trim().is_empty() {
                return Err(format!("set {idx}: exercise_id must not be empty"));
            }
            if !set.weight_kg.is_finite() || !(0.0..=1000.0).contains(&set.weight_kg) {
                return Err(format!(
                    "set {idx}: weight_kg must be between 0.0 and 1000.0"
                ));
            }
            if set.reps > 500 {
                return Err(format!("set {idx}: reps must be <= 500"));
            }
            if let Some(rir) = set.rir
                && rir > 10
            {
                return Err(format!("set {idx}: rir must be <= 10"));
            }
            if let Some(rest) = set.rest_seconds
                && rest > 1800
            {
                return Err(format!("set {idx}: rest_seconds must be <= 1800"));
            }
            if set.notes.chars().count() > 300 {
                return Err(format!("set {idx}: notes must be at most 300 characters"));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StrengthSession {
    pub id: String,
    pub date: String,
    pub title: String,
    pub mi_sport_record_id: Option<String>,
    pub duration_min: Option<u32>,
    pub session_rpe: Option<u8>,
    pub notes: String,
    pub sets: Vec<StrengthSet>,
    pub updated_at: String,
}
