use crate::domain::strength::Exercise;

pub fn builtin_exercises() -> Vec<Exercise> {
    serde_json::from_str(include_str!("open3d_catalog.json")).unwrap_or_default()
}
