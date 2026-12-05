use std::collections::HashMap;

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpineAssetsData {
    pub skeleton_filename: String,
    pub atlas_filename: String,
    pub raw_paths: HashMap<String, String>,
}