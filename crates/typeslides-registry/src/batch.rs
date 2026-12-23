//! The batch settings file, `<deck>/.typeslides/batch.json`: the data rows `typeslides batch`
//! makes one deck file of each, the document variables each row's values go to, and where the
//! files are written (`docs/design/deck-inputs.md`, 「일괄 생성」). Its JSON schema,
//! `catalog/batch.schema.json`, is generated from these types.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use typecore_registry::batch::{BatchExisting, BatchRows, BatchVariable};

/// Where the batch settings are among a deck's files.
pub const BATCH: &str = ".typeslides/batch.json";

/// The batch settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BatchFile {
    /// The data rows, one deck file each.
    pub rows: BatchRows,
    /// Document variable (its code name in the variables module) to the column or the
    /// column and format its value comes from. A variable not named keeps the deck's value.
    #[serde(default)]
    pub variables: BTreeMap<String, BatchVariable>,
    /// Document variant combinations (axis to choice id); each row makes one file per
    /// combination. Without any, each row makes one file of the deck's default variants.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variants: Vec<BTreeMap<String, String>>,
    /// The file name without its extension: `{column}` becomes the row's value in that column,
    /// `{변형}` the combination's name. Characters a file name cannot hold become `_`.
    pub name: String,
    /// The formats written for each file; the PPTX when none is named.
    #[serde(default = "default_formats")]
    pub formats: Vec<BatchFormat>,
    /// The folder the files are written to, a path from the deck folder to a folder outside it.
    pub out: String,
    /// What happens to a file of the same name in `out`.
    #[serde(default)]
    pub existing: BatchExisting,
    /// The keys of the rows to check and write; every row when none is named.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub only: Vec<String>,
}

impl BatchFile {
    /// The settings as the file holds them, a list with nothing in it left out.
    ///
    /// # Errors
    ///
    /// The settings do not write as JSON.
    pub fn written(&self) -> serde_json::Result<String> {
        serde_json::to_string_pretty(self).map(|text| format!("{text}\n"))
    }
}

fn default_formats() -> Vec<BatchFormat> {
    vec![BatchFormat::Pptx]
}

/// A format `typeslides batch` writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum BatchFormat {
    Pptx,
    Pdf,
}

impl BatchFormat {
    /// The file extension, without its dot.
    pub fn extension(self) -> &'static str {
        match self {
            BatchFormat::Pptx => "pptx",
            BatchFormat::Pdf => "pdf",
        }
    }
}

/// `catalog/batch.schema.json`.
pub fn batch_schema() -> String {
    let schema = schemars::schema_for!(BatchFile);
    format!("{:#}\n", schema.as_value())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_design_example_reads_back() {
        let text = r#"{
            "rows": { "file": "data/고객.xlsx", "range": "고객!A1:F121", "key": "회사명" },
            "variables": { "gogaekIreum": "회사명", "balpyoil": { "column": "일자", "format": "yyyy-mm-dd" } },
            "variants": [{ "language": "ko" }, { "language": "en" }],
            "name": "{회사명} 제안서 ({변형})",
            "formats": ["pptx", "pdf"],
            "out": "../분기 보고 데이터별 파일",
            "existing": "overwrite",
            "only": ["한빛상사", "미래물산"]
        }"#;
        let file: BatchFile = serde_json::from_str(text).expect("settings");
        assert_eq!(file.variables["balpyoil"].column(), "일자");
        assert_eq!(file.variables["balpyoil"].format(), Some("yyyy-mm-dd"));
        assert_eq!(file.variables["gogaekIreum"].format(), None);
        assert_eq!(file.formats, [BatchFormat::Pptx, BatchFormat::Pdf]);
        assert_eq!(file.existing, BatchExisting::Overwrite);
        let unknown = text.replace("\"out\"", "\"to\": 1, \"out\"");
        assert!(serde_json::from_str::<BatchFile>(&unknown).is_err());
        // What an app writes holds every part the file was opened with.
        let written = file.written().expect("writes");
        let again: BatchFile = serde_json::from_str(&written).expect("settings");
        assert_eq!(again, file);
    }

    #[test]
    fn a_list_with_nothing_in_it_is_left_out_of_the_file_written() {
        let text = r#"{ "rows": { "file": "a.csv", "key": "k" }, "name": "{k}", "out": "../out" }"#;
        let file: BatchFile = serde_json::from_str(text).expect("settings");
        let written = file.written().expect("writes");
        for left_out in ["variants", "only", "range"] {
            assert!(!written.contains(left_out), "{left_out}: {written}");
        }
        assert_eq!(
            serde_json::from_str::<BatchFile>(&written).expect("settings"),
            file
        );
    }

    #[test]
    fn the_schema_refuses_what_the_types_refuse() {
        let schema = batch_schema();
        assert!(schema.contains("\"additionalProperties\": false"));
        assert!(schema.contains("\"overwrite\"") && schema.contains("\"skip\""));
    }
}
