use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BiomarkerGroup {
    Metabolic,
    Lipids,
    LiverMuscle,
    Kidney,
    IronBlood,
    InflammationEndocrine,
}

impl BiomarkerGroup {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Metabolic => "Metabolic & Glycemic",
            Self::Lipids => "Cardiometabolic Lipids",
            Self::LiverMuscle => "Liver & Muscle",
            Self::Kidney => "Kidney Function",
            Self::IronBlood => "Iron & Blood",
            Self::InflammationEndocrine => "Inflammation, Micronutrients & Thyroid",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BiomarkerCode {
    Hba1c,
    FastingGlucose,
    FastingInsulin,
    TotalCholesterol,
    LdlC,
    HdlC,
    Triglycerides,
    ApoB,
    Ast,
    Alt,
    Ggt,
    TotalBilirubin,
    CreatineKinase,
    Creatinine,
    CystatinC,
    BunUrea,
    Hemoglobin,
    Hematocrit,
    Rbc,
    Mcv,
    Wbc,
    Platelets,
    Ferritin,
    UricAcid,
    DirectBilirubin,
    IndirectBilirubin,
    HsCrp,
    VitaminD,
    Tsh,
    Afp,
    PsaTotal,
    PsaFree,
}

impl BiomarkerCode {
    pub const ALL: [Self; 32] = [
        Self::Hba1c,
        Self::FastingGlucose,
        Self::FastingInsulin,
        Self::UricAcid,
        Self::TotalCholesterol,
        Self::LdlC,
        Self::HdlC,
        Self::Triglycerides,
        Self::ApoB,
        Self::Ast,
        Self::Alt,
        Self::Ggt,
        Self::TotalBilirubin,
        Self::DirectBilirubin,
        Self::IndirectBilirubin,
        Self::CreatineKinase,
        Self::Creatinine,
        Self::CystatinC,
        Self::BunUrea,
        Self::Hemoglobin,
        Self::Hematocrit,
        Self::Rbc,
        Self::Mcv,
        Self::Wbc,
        Self::Platelets,
        Self::Ferritin,
        Self::HsCrp,
        Self::VitaminD,
        Self::Tsh,
        Self::Afp,
        Self::PsaTotal,
        Self::PsaFree,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Hba1c => "hba1c",
            Self::FastingGlucose => "fasting_glucose",
            Self::FastingInsulin => "fasting_insulin",
            Self::TotalCholesterol => "total_cholesterol",
            Self::LdlC => "ldl_c",
            Self::HdlC => "hdl_c",
            Self::Triglycerides => "triglycerides",
            Self::ApoB => "apo_b",
            Self::Ast => "ast",
            Self::Alt => "alt",
            Self::Ggt => "ggt",
            Self::TotalBilirubin => "total_bilirubin",
            Self::CreatineKinase => "creatine_kinase",
            Self::Creatinine => "creatinine",
            Self::CystatinC => "cystatin_c",
            Self::BunUrea => "bun_urea",
            Self::Hemoglobin => "hemoglobin",
            Self::Hematocrit => "hematocrit",
            Self::Rbc => "rbc",
            Self::Mcv => "mcv",
            Self::Wbc => "wbc",
            Self::Platelets => "platelets",
            Self::Ferritin => "ferritin",
            Self::UricAcid => "uric_acid",
            Self::DirectBilirubin => "direct_bilirubin",
            Self::IndirectBilirubin => "indirect_bilirubin",
            Self::HsCrp => "hs_crp",
            Self::VitaminD => "vitamin_d",
            Self::Tsh => "tsh",
            Self::Afp => "afp",
            Self::PsaTotal => "psa_total",
            Self::PsaFree => "psa_free",
        }
    }

    pub fn from_code(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|b| b.as_str() == s)
    }

    pub const fn spec(self) -> BiomarkerSpec {
        match self {
            Self::Hba1c => BiomarkerSpec {
                code: self,
                name: "HbA1c",
                group: BiomarkerGroup::Metabolic,
                si_unit: "%",
                us_unit: "%",
                us_to_si_factor: 1.0,
                min_si: 3.0,
                max_si: 18.0,
                default_ref_low_si: 4.0,
                default_ref_high_si: 5.6,
                rcv_up_pct: 5.0,
                rcv_down_pct: 5.0,
                fresh_days: 90,
                stale_days: 180,
            },
            Self::FastingGlucose => BiomarkerSpec {
                code: self,
                name: "Fasting Glucose",
                group: BiomarkerGroup::Metabolic,
                si_unit: "mmol/L",
                us_unit: "mg/dL",
                us_to_si_factor: 0.0555,
                min_si: 1.5,
                max_si: 35.0,
                default_ref_low_si: 3.9,
                default_ref_high_si: 5.5,
                rcv_up_pct: 15.0,
                rcv_down_pct: 15.0,
                fresh_days: 30,
                stale_days: 90,
            },
            Self::FastingInsulin => BiomarkerSpec {
                code: self,
                name: "Fasting Insulin",
                group: BiomarkerGroup::Metabolic,
                si_unit: "pmol/L",
                us_unit: "µIU/mL",
                us_to_si_factor: 6.945,
                min_si: 5.0,
                max_si: 1500.0,
                default_ref_low_si: 14.0,
                default_ref_high_si: 140.0,
                rcv_up_pct: 35.0,
                rcv_down_pct: 30.0,
                fresh_days: 60,
                stale_days: 180,
            },
            Self::TotalCholesterol => BiomarkerSpec {
                code: self,
                name: "Total Cholesterol",
                group: BiomarkerGroup::Lipids,
                si_unit: "mmol/L",
                us_unit: "mg/dL",
                us_to_si_factor: 0.02586,
                min_si: 1.5,
                max_si: 15.0,
                default_ref_low_si: 3.0,
                default_ref_high_si: 5.2,
                rcv_up_pct: 16.0,
                rcv_down_pct: 16.0,
                fresh_days: 180,
                stale_days: 365,
            },
            Self::LdlC => BiomarkerSpec {
                code: self,
                name: "LDL-C",
                group: BiomarkerGroup::Lipids,
                si_unit: "mmol/L",
                us_unit: "mg/dL",
                us_to_si_factor: 0.02586,
                min_si: 0.5,
                max_si: 12.0,
                default_ref_low_si: 0.0,
                default_ref_high_si: 3.3,
                rcv_up_pct: 23.0,
                rcv_down_pct: 23.0,
                fresh_days: 180,
                stale_days: 365,
            },
            Self::HdlC => BiomarkerSpec {
                code: self,
                name: "HDL-C",
                group: BiomarkerGroup::Lipids,
                si_unit: "mmol/L",
                us_unit: "mg/dL",
                us_to_si_factor: 0.02586,
                min_si: 0.3,
                max_si: 4.5,
                default_ref_low_si: 1.0,
                default_ref_high_si: 2.5,
                rcv_up_pct: 18.0,
                rcv_down_pct: 18.0,
                fresh_days: 180,
                stale_days: 365,
            },
            Self::Triglycerides => BiomarkerSpec {
                code: self,
                name: "Triglycerides",
                group: BiomarkerGroup::Lipids,
                si_unit: "mmol/L",
                us_unit: "mg/dL",
                us_to_si_factor: 0.01129,
                min_si: 0.2,
                max_si: 25.0,
                default_ref_low_si: 0.0,
                default_ref_high_si: 1.7,
                // SCIENCE: Log-normal asymmetrical RCV per EFLM/Fokkema
                rcv_up_pct: 65.0,
                rcv_down_pct: 40.0,
                fresh_days: 180,
                stale_days: 365,
            },
            Self::ApoB => BiomarkerSpec {
                code: self,
                name: "ApoB",
                group: BiomarkerGroup::Lipids,
                si_unit: "g/L",
                us_unit: "mg/dL",
                us_to_si_factor: 0.01,
                min_si: 0.2,
                max_si: 3.0,
                default_ref_low_si: 0.4,
                default_ref_high_si: 1.0,
                rcv_up_pct: 20.0,
                rcv_down_pct: 20.0,
                fresh_days: 180,
                stale_days: 365,
            },
            Self::Ast => BiomarkerSpec {
                code: self,
                name: "AST (GOT)",
                group: BiomarkerGroup::LiverMuscle,
                si_unit: "U/L",
                us_unit: "U/L",
                us_to_si_factor: 1.0,
                min_si: 5.0,
                max_si: 5000.0,
                default_ref_low_si: 0.0,
                default_ref_high_si: 40.0,
                rcv_up_pct: 28.0,
                rcv_down_pct: 28.0,
                fresh_days: 14,
                stale_days: 30,
            },
            Self::Alt => BiomarkerSpec {
                code: self,
                name: "ALT (GPT)",
                group: BiomarkerGroup::LiverMuscle,
                si_unit: "U/L",
                us_unit: "U/L",
                us_to_si_factor: 1.0,
                min_si: 5.0,
                max_si: 5000.0,
                default_ref_low_si: 0.0,
                default_ref_high_si: 40.0,
                rcv_up_pct: 28.0,
                rcv_down_pct: 28.0,
                fresh_days: 14,
                stale_days: 30,
            },
            Self::Ggt => BiomarkerSpec {
                code: self,
                name: "GGT",
                group: BiomarkerGroup::LiverMuscle,
                si_unit: "U/L",
                us_unit: "U/L",
                us_to_si_factor: 1.0,
                min_si: 3.0,
                max_si: 2000.0,
                default_ref_low_si: 0.0,
                default_ref_high_si: 60.0,
                rcv_up_pct: 26.0,
                rcv_down_pct: 26.0,
                fresh_days: 30,
                stale_days: 90,
            },
            Self::TotalBilirubin => BiomarkerSpec {
                code: self,
                name: "Total Bilirubin",
                group: BiomarkerGroup::LiverMuscle,
                si_unit: "µmol/L",
                us_unit: "mg/dL",
                us_to_si_factor: 17.1,
                min_si: 1.0,
                max_si: 500.0,
                default_ref_low_si: 3.0,
                default_ref_high_si: 21.0,
                rcv_up_pct: 40.0,
                rcv_down_pct: 30.0,
                fresh_days: 30,
                stale_days: 90,
            },
            Self::CreatineKinase => BiomarkerSpec {
                code: self,
                name: "Creatine Kinase (CK)",
                group: BiomarkerGroup::LiverMuscle,
                si_unit: "U/L",
                us_unit: "U/L",
                us_to_si_factor: 1.0,
                min_si: 10.0,
                max_si: 100000.0,
                default_ref_low_si: 30.0,
                default_ref_high_si: 200.0,
                rcv_up_pct: 70.0,
                rcv_down_pct: 45.0,
                fresh_days: 14,
                stale_days: 30,
            },
            Self::Creatinine => BiomarkerSpec {
                code: self,
                name: "Creatinine",
                group: BiomarkerGroup::Kidney,
                si_unit: "µmol/L",
                us_unit: "mg/dL",
                us_to_si_factor: 88.4,
                min_si: 25.0,
                max_si: 1500.0,
                default_ref_low_si: 62.0,
                default_ref_high_si: 115.0,
                rcv_up_pct: 14.0,
                rcv_down_pct: 14.0,
                fresh_days: 90,
                stale_days: 180,
            },
            Self::CystatinC => BiomarkerSpec {
                code: self,
                name: "Cystatin C",
                group: BiomarkerGroup::Kidney,
                si_unit: "mg/L",
                us_unit: "mg/L",
                us_to_si_factor: 1.0,
                min_si: 0.3,
                max_si: 10.0,
                default_ref_low_si: 0.55,
                default_ref_high_si: 1.02,
                rcv_up_pct: 11.0,
                rcv_down_pct: 11.0,
                fresh_days: 90,
                stale_days: 180,
            },
            Self::BunUrea => BiomarkerSpec {
                code: self,
                name: "Urea (BUN)",
                group: BiomarkerGroup::Kidney,
                si_unit: "mmol/L",
                us_unit: "mg/dL",
                us_to_si_factor: 0.357,
                min_si: 1.0,
                max_si: 60.0,
                default_ref_low_si: 2.5,
                default_ref_high_si: 7.5,
                rcv_up_pct: 30.0,
                rcv_down_pct: 30.0,
                fresh_days: 30,
                stale_days: 90,
            },
            Self::Hemoglobin => BiomarkerSpec {
                code: self,
                name: "Hemoglobin",
                group: BiomarkerGroup::IronBlood,
                si_unit: "g/L",
                us_unit: "g/dL",
                us_to_si_factor: 10.0,
                min_si: 50.0,
                max_si: 220.0,
                default_ref_low_si: 130.0,
                default_ref_high_si: 175.0,
                rcv_up_pct: 8.5,
                rcv_down_pct: 8.5,
                fresh_days: 90,
                stale_days: 180,
            },
            Self::Ferritin => BiomarkerSpec {
                code: self,
                name: "Ferritin",
                group: BiomarkerGroup::IronBlood,
                si_unit: "µg/L",
                us_unit: "ng/mL",
                us_to_si_factor: 1.0,
                min_si: 2.0,
                max_si: 3000.0,
                default_ref_low_si: 30.0,
                default_ref_high_si: 300.0,
                // SCIENCE: Log-normal asymmetrical RCV per EFLM
                rcv_up_pct: 45.0,
                rcv_down_pct: 31.0,
                fresh_days: 90,
                stale_days: 180,
            },
            Self::HsCrp => BiomarkerSpec {
                code: self,
                name: "hs-CRP",
                group: BiomarkerGroup::InflammationEndocrine,
                si_unit: "mg/L",
                us_unit: "mg/L",
                us_to_si_factor: 1.0,
                min_si: 0.05,
                max_si: 300.0,
                default_ref_low_si: 0.0,
                default_ref_high_si: 3.0,
                // SCIENCE: Log-normal asymmetrical RCV per EFLM
                rcv_up_pct: 115.0,
                rcv_down_pct: 54.0,
                fresh_days: 14,
                stale_days: 30,
            },
            Self::VitaminD => BiomarkerSpec {
                code: self,
                name: "25(OH) Vitamin D",
                group: BiomarkerGroup::InflammationEndocrine,
                si_unit: "nmol/L",
                us_unit: "ng/mL",
                us_to_si_factor: 2.496,
                min_si: 10.0,
                max_si: 500.0,
                default_ref_low_si: 75.0,
                default_ref_high_si: 250.0,
                rcv_up_pct: 23.0,
                rcv_down_pct: 23.0,
                fresh_days: 90,
                stale_days: 180,
            },
            Self::Tsh => BiomarkerSpec {
                code: self,
                name: "TSH",
                group: BiomarkerGroup::InflammationEndocrine,
                si_unit: "mIU/L",
                us_unit: "mIU/L",
                us_to_si_factor: 1.0,
                min_si: 0.01,
                max_si: 100.0,
                default_ref_low_si: 0.4,
                default_ref_high_si: 4.5,
                // SCIENCE: Log-normal asymmetrical RCV per EFLM
                rcv_up_pct: 64.0,
                rcv_down_pct: 39.0,
                fresh_days: 90,
                stale_days: 180,
            },
            Self::UricAcid => BiomarkerSpec {
                code: self,
                name: "Uric Acid",
                group: BiomarkerGroup::Metabolic,
                si_unit: "µmol/L",
                us_unit: "mg/dL",
                us_to_si_factor: 59.48,
                min_si: 50.0,
                max_si: 1200.0,
                default_ref_low_si: 120.0,
                default_ref_high_si: 420.0,
                rcv_up_pct: 25.0,
                rcv_down_pct: 25.0,
                fresh_days: 90,
                stale_days: 180,
            },
            Self::DirectBilirubin => BiomarkerSpec {
                code: self,
                name: "Direct Bilirubin",
                group: BiomarkerGroup::LiverMuscle,
                si_unit: "µmol/L",
                us_unit: "mg/dL",
                us_to_si_factor: 17.1,
                min_si: 0.0,
                max_si: 300.0,
                default_ref_low_si: 0.0,
                default_ref_high_si: 6.0,
                rcv_up_pct: 40.0,
                rcv_down_pct: 30.0,
                fresh_days: 30,
                stale_days: 90,
            },
            Self::IndirectBilirubin => BiomarkerSpec {
                code: self,
                name: "Indirect Bilirubin",
                group: BiomarkerGroup::LiverMuscle,
                si_unit: "µmol/L",
                us_unit: "mg/dL",
                us_to_si_factor: 17.1,
                min_si: 0.0,
                max_si: 300.0,
                default_ref_low_si: 0.0,
                default_ref_high_si: 17.0,
                rcv_up_pct: 40.0,
                rcv_down_pct: 30.0,
                fresh_days: 30,
                stale_days: 90,
            },
            Self::Hematocrit => BiomarkerSpec {
                code: self,
                name: "Hematocrit (HCT)",
                group: BiomarkerGroup::IronBlood,
                si_unit: "%",
                us_unit: "%",
                us_to_si_factor: 1.0,
                min_si: 15.0,
                max_si: 65.0,
                default_ref_low_si: 40.0,
                default_ref_high_si: 47.0,
                rcv_up_pct: 8.5,
                rcv_down_pct: 8.5,
                fresh_days: 90,
                stale_days: 180,
            },
            Self::Rbc => BiomarkerSpec {
                code: self,
                name: "RBC",
                group: BiomarkerGroup::IronBlood,
                si_unit: "T/L",
                us_unit: "M/µL",
                us_to_si_factor: 1.0,
                min_si: 1.5,
                max_si: 8.5,
                default_ref_low_si: 4.3,
                default_ref_high_si: 5.72,
                rcv_up_pct: 8.5,
                rcv_down_pct: 8.5,
                fresh_days: 90,
                stale_days: 180,
            },
            Self::Mcv => BiomarkerSpec {
                code: self,
                name: "MCV",
                group: BiomarkerGroup::IronBlood,
                si_unit: "fL",
                us_unit: "fL",
                us_to_si_factor: 1.0,
                min_si: 50.0,
                max_si: 130.0,
                default_ref_low_si: 80.0,
                default_ref_high_si: 100.0,
                rcv_up_pct: 4.0,
                rcv_down_pct: 4.0,
                fresh_days: 90,
                stale_days: 180,
            },
            Self::Wbc => BiomarkerSpec {
                code: self,
                name: "WBC",
                group: BiomarkerGroup::IronBlood,
                si_unit: "G/L",
                us_unit: "K/µL",
                us_to_si_factor: 1.0,
                min_si: 0.5,
                max_si: 100.0,
                default_ref_low_si: 3.9,
                default_ref_high_si: 10.0,
                rcv_up_pct: 32.0,
                rcv_down_pct: 32.0,
                fresh_days: 14,
                stale_days: 30,
            },
            Self::Platelets => BiomarkerSpec {
                code: self,
                name: "Platelets (PLT)",
                group: BiomarkerGroup::IronBlood,
                si_unit: "G/L",
                us_unit: "K/µL",
                us_to_si_factor: 1.0,
                min_si: 20.0,
                max_si: 1500.0,
                default_ref_low_si: 150.0,
                default_ref_high_si: 450.0,
                rcv_up_pct: 25.0,
                rcv_down_pct: 25.0,
                fresh_days: 90,
                stale_days: 180,
            },
            Self::Afp => BiomarkerSpec {
                code: self,
                name: "AFP",
                group: BiomarkerGroup::InflammationEndocrine,
                si_unit: "ng/mL",
                us_unit: "ng/mL",
                us_to_si_factor: 1.0,
                min_si: 0.0,
                max_si: 5000.0,
                default_ref_low_si: 0.0,
                default_ref_high_si: 10.0,
                rcv_up_pct: 35.0,
                rcv_down_pct: 35.0,
                fresh_days: 180,
                stale_days: 365,
            },
            Self::PsaTotal => BiomarkerSpec {
                code: self,
                name: "Total PSA",
                group: BiomarkerGroup::InflammationEndocrine,
                si_unit: "ng/mL",
                us_unit: "ng/mL",
                us_to_si_factor: 1.0,
                min_si: 0.0,
                max_si: 500.0,
                default_ref_low_si: 0.0,
                default_ref_high_si: 4.0,
                rcv_up_pct: 50.0,
                rcv_down_pct: 50.0,
                fresh_days: 180,
                stale_days: 365,
            },
            Self::PsaFree => BiomarkerSpec {
                code: self,
                name: "Free PSA",
                group: BiomarkerGroup::InflammationEndocrine,
                si_unit: "ng/mL",
                us_unit: "ng/mL",
                us_to_si_factor: 1.0,
                min_si: 0.0,
                max_si: 100.0,
                default_ref_low_si: 0.0,
                default_ref_high_si: 1.4,
                rcv_up_pct: 50.0,
                rcv_down_pct: 50.0,
                fresh_days: 180,
                stale_days: 365,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct BiomarkerSpec {
    pub code: BiomarkerCode,
    pub name: &'static str,
    pub group: BiomarkerGroup,
    pub si_unit: &'static str,
    pub us_unit: &'static str,
    pub us_to_si_factor: f64,
    pub min_si: f64,
    pub max_si: f64,
    pub default_ref_low_si: f64,
    pub default_ref_high_si: f64,
    pub rcv_up_pct: f64,
    pub rcv_down_pct: f64,
    pub fresh_days: i64,
    pub stale_days: i64,
}

impl BiomarkerSpec {
    pub fn to_si(&self, value: f64, system: UnitSystem) -> f64 {
        match system {
            UnitSystem::Si => value,
            UnitSystem::Us => value * self.us_to_si_factor,
        }
    }

    pub fn from_si(&self, value_si: f64, system: UnitSystem) -> f64 {
        match system {
            UnitSystem::Si => value_si,
            UnitSystem::Us => value_si / self.us_to_si_factor,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnitSystem {
    Si,
    Us,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DrawPeriod {
    Morning,
    Afternoon,
    Unknown,
}

impl DrawPeriod {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Morning => "morning",
            Self::Afternoon => "afternoon",
            Self::Unknown => "unknown",
        }
    }

    pub fn from_str_or_unknown(s: &str) -> Self {
        match s {
            "morning" => Self::Morning,
            "afternoon" => Self::Afternoon,
            _ => Self::Unknown,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SupplementCode {
    Creatine,
    WheyProtein,
    Magnesium,
    VitaminD,
    BiotinBComplex,
    VitaminC,
    Iron,
    Zinc,
    Omega3,
}

impl SupplementCode {
    pub const ALL: [Self; 9] = [
        Self::Creatine,
        Self::WheyProtein,
        Self::Magnesium,
        Self::VitaminD,
        Self::BiotinBComplex,
        Self::VitaminC,
        Self::Iron,
        Self::Zinc,
        Self::Omega3,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Creatine => "creatine",
            Self::WheyProtein => "whey_protein",
            Self::Magnesium => "magnesium",
            Self::VitaminD => "vitamin_d",
            Self::BiotinBComplex => "biotin_b_complex",
            Self::VitaminC => "vitamin_c",
            Self::Iron => "iron",
            Self::Zinc => "zinc",
            Self::Omega3 => "omega3",
        }
    }

    pub fn from_code(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.as_str() == s)
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Creatine => "Creatine",
            Self::WheyProtein => "Whey / High Protein",
            Self::Magnesium => "Magnesium",
            Self::VitaminD => "Vitamin D",
            Self::BiotinBComplex => "Biotin / B-Complex",
            Self::VitaminC => "Vitamin C",
            Self::Iron => "Iron",
            Self::Zinc => "Zinc",
            Self::Omega3 => "Omega-3 (EPA/DHA)",
        }
    }

    pub const fn dose_unit(self) -> &'static str {
        match self {
            Self::Creatine => "g/d",
            Self::WheyProtein => "g/d",
            Self::Magnesium => "mg/d",
            Self::VitaminD => "IU/d",
            Self::BiotinBComplex => "mg/d",
            Self::VitaminC => "g/d",
            Self::Iron => "mg/d",
            Self::Zinc => "mg/d",
            Self::Omega3 => "g/d",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserSupplement {
    pub code: SupplementCode,
    pub is_active: bool,
    pub daily_dose: Option<f64>,
    pub started_at: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SupplementSnapshotItem {
    pub code: SupplementCode,
    pub daily_dose: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LabObservation {
    pub id: String,
    pub biomarker: BiomarkerCode,
    pub value_si: f64,
    pub unit_entered: UnitSystem,
    pub ref_low_si: Option<f64>,
    pub ref_high_si: Option<f64>,
    pub collected_at: String,
    pub fasting: Option<bool>,
    pub draw_period: DrawPeriod,
    pub supplements_snapshot: Vec<SupplementSnapshotItem>,
    pub notes: String,
    pub created_at: String,
}

#[derive(Debug, Error)]
pub enum LabValidationError {
    #[error("invalid date format (expected YYYY-MM-DD): {0}")]
    InvalidDate(String),
    #[error(
        "value for {biomarker} ({value_si} {unit}) is outside physiological bounds [{min}..{max}]"
    )]
    OutOfPlausibilityBounds {
        biomarker: &'static str,
        value_si: f64,
        unit: &'static str,
        min: f64,
        max: f64,
    },
    #[error("reference low ({low}) must be less than reference high ({high})")]
    InvalidReferenceRange { low: f64, high: f64 },
}

pub fn validate_observation_input(
    biomarker: BiomarkerCode,
    value_si: f64,
    ref_low_si: Option<f64>,
    ref_high_si: Option<f64>,
    collected_at: &str,
) -> Result<(), LabValidationError> {
    if NaiveDate::parse_from_str(collected_at, "%Y-%m-%d").is_err() {
        return Err(LabValidationError::InvalidDate(collected_at.to_string()));
    }
    let spec = biomarker.spec();
    if !value_si.is_finite() || value_si < spec.min_si || value_si > spec.max_si {
        return Err(LabValidationError::OutOfPlausibilityBounds {
            biomarker: spec.name,
            value_si,
            unit: spec.si_unit,
            min: spec.min_si,
            max: spec.max_si,
        });
    }
    if let (Some(low), Some(high)) = (ref_low_si, ref_high_si)
        && low >= high
    {
        return Err(LabValidationError::InvalidReferenceRange { low, high });
    }
    Ok(())
}
