//! The specification export and standalone JSONL training data in `dataset/`.
//!
//! Only `nucleoid.spec.jsonl` is generated from Markdown. Regenerate it with
//!
//! ```text
//! UPDATE_DATASET=1 cargo test --test dataset
//! ```
//!
//! Synthesized records are maintained directly as JSONL, without
//! duplicate Markdown sources. They are training data, not normative tests.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use nucleoid::Runtime;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// One case as the dataset publishes it.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Record {
    id: String,
    description: String,
    code: String,
    /// `return` is a Rust keyword, so the field is named for what it holds and
    /// renamed when reading and writing JSONL.
    #[serde(rename = "return")]
    returns: Option<String>,
}

const SPEC_DOCUMENT: &str = include_str!("../nucleoid.spec.md");

const SPEC_RECORDS: usize = 1202;
const SYNTH_RECORDS: usize = 2_944;
const SYNTH_19_RECORDS: usize = 51;
const SYNTH_21_RECORDS: usize = 120;
const SYNTH_22_RECORDS: usize = 5;
const SYNTH_23_RECORDS: usize = 5;
const SYNTH_24_RECORDS: usize = 4;
const SYNTH_25_RECORDS: usize = 4;
const SYNTH_26_RECORDS: usize = 4;
const SYNTH_27_RECORDS: usize = 4;
const SYNTH_28_RECORDS: usize = 4;
const SYNTH_29_RECORDS: usize = 4;
const SYNTH_30_RECORDS: usize = 4;
const SYNTH_31_RECORDS: usize = 5;
const SYNTH_33_RECORDS: usize = 4;
const SYNTH_34_RECORDS: usize = 6;
const SYNTH_35_RECORDS: usize = 4;
const SYNTH_36_RECORDS: usize = 4;
const SYNTH_37_RECORDS: usize = 4;
const SYNTH_38_RECORDS: usize = 4;
const SYNTH_39_RECORDS: usize = 4;
const SYNTH_40_RECORDS: usize = 6;
const SYNTH_41_RECORDS: usize = 7;
const SYNTH_42_RECORDS: usize = 7;
const SYNTH_43_RECORDS: usize = 7;
const SYNTH_44_RECORDS: usize = 7;
const SYNTH_45_RECORDS: usize = 8;
const SYNTH_46_RECORDS: usize = 8;
const SYNTH_47_RECORDS: usize = 8;
const SYNTH_48_RECORDS: usize = 19;
const SYNTH_49_RECORDS: usize = 11;
const SYNTH_50_RECORDS: usize = 8;
const SYNTH_51_RECORDS: usize = 8;
const SYNTH_52_RECORDS: usize = 8;
const SYNTH_53_RECORDS: usize = 8;
const SYNTH_54_RECORDS: usize = 8;
const SYNTH_55_RECORDS: usize = 8;
const SYNTH_56_RECORDS: usize = 8;
const SYNTH_57_RECORDS: usize = 8;
const SYNTH_58_RECORDS: usize = 8;
const SYNTH_59_RECORDS: usize = 8;
const SYNTH_60_RECORDS: usize = 9;
const SYNTH_61_RECORDS: usize = 9;
const SYNTH_62_RECORDS: usize = 8;
const SYNTH_63_RECORDS: usize = 8;
const SYNTH_64_RECORDS: usize = 8;
const SYNTH_65_RECORDS: usize = 9;
const SYNTH_66_RECORDS: usize = 4;
const SYNTH_67_RECORDS: usize = 8;
const SYNTH_68_RECORDS: usize = 8;
const SYNTH_69_RECORDS: usize = 8;
const SYNTH_70_RECORDS: usize = 10;
const SYNTH_71_RECORDS: usize = 10;
const SYNTH_72_RECORDS: usize = 9;
const SYNTH_73_RECORDS: usize = 12;
const SYNTH_74_RECORDS: usize = 11;
const SYNTH_75_RECORDS: usize = 13;
const SYNTH_76_RECORDS: usize = 12;
const SYNTH_77_RECORDS: usize = 12;
const SYNTH_78_RECORDS: usize = 12;
const SYNTH_79_RECORDS: usize = 12;
const SYNTH_80_RECORDS: usize = 14;
const SYNTH_81_RECORDS: usize = 15;
const SYNTH_82_RECORDS: usize = 17;
const SYNTH_83_RECORDS: usize = 16;
const SYNTH_84_RECORDS: usize = 12;
const SYNTH_85_RECORDS: usize = 12;
const SYNTH_86_RECORDS: usize = 16;
const SYNTH_87_RECORDS: usize = 12;
const SYNTH_88_RECORDS: usize = 12;
const SYNTH_89_RECORDS: usize = 12;
const SYNTH_90_RECORDS: usize = 12;
const SYNTH_91_RECORDS: usize = 12;
const SYNTH_92_RECORDS: usize = 12;
const SYNTH_93_RECORDS: usize = 16;
const SYNTH_94_RECORDS: usize = 3;
const SYNTH_95_RECORDS: usize = 12;
const SYNTH_96_RECORDS: usize = 12;
const SYNTH_134_RECORDS: usize = 2;
const SYNTH_136_RECORDS: usize = 8;
const SYNTH_137_RECORDS: usize = 2;
const SYNTH_139_RECORDS: usize = 12;
const SYNTH_147_RECORDS: usize = 3;
const SYNTH_148_RECORDS: usize = 12;
const SYNTH_157_RECORDS: usize = 12;
const SYNTH_159_RECORDS: usize = 12;
const SYNTH_162_RECORDS: usize = 12;
const SYNTH_164_RECORDS: usize = 12;
const SYNTH_167_RECORDS: usize = 12;
const SYNTH_169_RECORDS: usize = 12;
const SYNTH_172_RECORDS: usize = 12;
const SYNTH_174_RECORDS: usize = 12;
const SYNTH_175_RECORDS: usize = 12;
const SYNTH_176_RECORDS: usize = 12;
const SYNTH_177_RECORDS: usize = 13;
const SYNTH_178_RECORDS: usize = 14;
const SYNTH_179_RECORDS: usize = 12;
const SYNTH_180_RECORDS: usize = 12;
const SYNTH_181_RECORDS: usize = 13;
const SYNTH_182_RECORDS: usize = 12;
const SYNTH_183_RECORDS: usize = 12;
const SYNTH_184_RECORDS: usize = 12;
const SYNTH_186_RECORDS: usize = 12;
const SYNTH_188_RECORDS: usize = 12;
const SYNTH_189_RECORDS: usize = 12;
const SYNTH_190_RECORDS: usize = 12;
const SYNTH_192_RECORDS: usize = 12;
const SYNTH_193_RECORDS: usize = 12;
const SYNTH_195_RECORDS: usize = 12;
const SYNTH_196_RECORDS: usize = 12;
const SYNTH_197_RECORDS: usize = 12;
const SYNTH_198_RECORDS: usize = 12;
const SYNTH_199_RECORDS: usize = 12;
const SYNTH_200_RECORDS: usize = 12;
const SYNTH_201_RECORDS: usize = 12;
const SYNTH_202_RECORDS: usize = 12;
const SYNTH_204_RECORDS: usize = 12;
const SYNTH_206_RECORDS: usize = 12;
const SYNTH_207_RECORDS: usize = 12;
const SYNTH_208_RECORDS: usize = 12;
const SYNTH_209_RECORDS: usize = 12;
const SYNTH_210_RECORDS: usize = 12;
const SYNTH_211_RECORDS: usize = 12;
const SYNTH_212_RECORDS: usize = 12;
const SYNTH_213_RECORDS: usize = 12;
const SYNTH_214_RECORDS: usize = 12;
const SYNTH_217_RECORDS: usize = 12;
const SYNTH_219_RECORDS: usize = 12;
const SYNTH_220_RECORDS: usize = 12;
const SYNTH_218_RECORDS: usize = 12;
const SYNTH_222_RECORDS: usize = 12;
const SYNTH_225_RECORDS: usize = 12;
const SYNTH_226_RECORDS: usize = 12;
const SYNTH_227_RECORDS: usize = 12;
const SYNTH_228_RECORDS: usize = 12;
const SYNTH_229_RECORDS: usize = 12;
const SYNTH_230_RECORDS: usize = 12;
const SYNTH_232_RECORDS: usize = 12;
const SYNTH_233_RECORDS: usize = 12;
const SYNTH_234_RECORDS: usize = 12;
const SYNTH_235_RECORDS: usize = 12;
const SYNTH_236_RECORDS: usize = 12;
const SYNTH_237_RECORDS: usize = 12;
const SYNTH_239_RECORDS: usize = 12;
const SYNTH_240_RECORDS: usize = 12;
const SYNTH_241_RECORDS: usize = 12;
const SYNTH_243_RECORDS: usize = 12;
const SYNTH_245_RECORDS: usize = 12;
const SYNTH_246_RECORDS: usize = 12;
const SYNTH_249_RECORDS: usize = 12;
const SYNTH_250_RECORDS: usize = 12;
const SYNTH_251_RECORDS: usize = 12;
const SYNTH_252_RECORDS: usize = 12;
const SYNTH_253_RECORDS: usize = 12;
const SYNTH_255_RECORDS: usize = 12;
const SYNTH_256_RECORDS: usize = 12;
const SYNTH_260_RECORDS: usize = 12;
const SYNTH_261_RECORDS: usize = 12;
const SYNTH_262_RECORDS: usize = 12;
const SYNTH_263_RECORDS: usize = 12;
const SYNTH_266_RECORDS: usize = 12;
const SYNTH_267_RECORDS: usize = 12;
const SYNTH_268_RECORDS: usize = 12;
const SYNTH_269_RECORDS: usize = 12;
const SYNTH_270_RECORDS: usize = 12;
const SYNTH_271_RECORDS: usize = 12;
const SYNTH_272_RECORDS: usize = 12;
const SYNTH_274_RECORDS: usize = 12;
const SYNTH_275_RECORDS: usize = 12;
const SYNTH_278_RECORDS: usize = 12;
const SYNTH_285_RECORDS: usize = 12;
const SYNTH_286_RECORDS: usize = 12;
const SYNTH_287_RECORDS: usize = 12;
const SYNTH_289_RECORDS: usize = 12;
const SYNTH_290_RECORDS: usize = 12;
const SYNTH_291_RECORDS: usize = 12;
const SYNTH_294_RECORDS: usize = 12;

#[test]
fn dataset_contains_only_jsonl_files() {
    assert!(
        !path("docs/dataset").exists(),
        "do not recreate duplicate Markdown dataset sources in docs/dataset/"
    );
    for entry in fs::read_dir(path("dataset")).expect("dataset/ must be readable") {
        let entry = entry.expect("a dataset directory entry must be readable");
        let path = entry.path();
        assert!(
            entry
                .file_type()
                .expect("a dataset entry's type must be readable")
                .is_file()
                && path
                    .extension()
                    .is_some_and(|extension| extension == "jsonl"),
            "dataset/ must contain only .jsonl files; found {}",
            path.display()
        );
    }
}

#[test]
fn synthesized_records_keep_their_identifiers_and_fields() {
    let sets = synthesized_sets();
    assert!(!sets.is_empty(), "dataset/ must contain synthesized JSONL");
    let mut total = 0;

    for (number, records) in &sets {
        check_record_fields(records, &format!("synth-{number}"));
        total += records.len();
    }
    assert_eq!(
        total, SYNTH_RECORDS,
        "update the training corpus size deliberately"
    );
    for (number, expected) in [
        ("19", SYNTH_19_RECORDS),
        ("21", SYNTH_21_RECORDS),
        ("22", SYNTH_22_RECORDS),
        ("23", SYNTH_23_RECORDS),
        ("24", SYNTH_24_RECORDS),
        ("25", SYNTH_25_RECORDS),
        ("26", SYNTH_26_RECORDS),
        ("27", SYNTH_27_RECORDS),
        ("28", SYNTH_28_RECORDS),
        ("29", SYNTH_29_RECORDS),
        ("30", SYNTH_30_RECORDS),
        ("31", SYNTH_31_RECORDS),
        ("33", SYNTH_33_RECORDS),
        ("34", SYNTH_34_RECORDS),
        ("35", SYNTH_35_RECORDS),
        ("36", SYNTH_36_RECORDS),
        ("37", SYNTH_37_RECORDS),
        ("38", SYNTH_38_RECORDS),
        ("39", SYNTH_39_RECORDS),
        ("40", SYNTH_40_RECORDS),
        ("41", SYNTH_41_RECORDS),
        ("42", SYNTH_42_RECORDS),
        ("43", SYNTH_43_RECORDS),
        ("44", SYNTH_44_RECORDS),
        ("45", SYNTH_45_RECORDS),
        ("46", SYNTH_46_RECORDS),
        ("47", SYNTH_47_RECORDS),
        ("48", SYNTH_48_RECORDS),
        ("49", SYNTH_49_RECORDS),
        ("50", SYNTH_50_RECORDS),
        ("51", SYNTH_51_RECORDS),
        ("52", SYNTH_52_RECORDS),
        ("53", SYNTH_53_RECORDS),
        ("54", SYNTH_54_RECORDS),
        ("55", SYNTH_55_RECORDS),
        ("56", SYNTH_56_RECORDS),
        ("57", SYNTH_57_RECORDS),
        ("58", SYNTH_58_RECORDS),
        ("59", SYNTH_59_RECORDS),
        ("60", SYNTH_60_RECORDS),
        ("61", SYNTH_61_RECORDS),
        ("62", SYNTH_62_RECORDS),
        ("63", SYNTH_63_RECORDS),
        ("64", SYNTH_64_RECORDS),
        ("65", SYNTH_65_RECORDS),
        ("66", SYNTH_66_RECORDS),
        ("67", SYNTH_67_RECORDS),
        ("68", SYNTH_68_RECORDS),
        ("69", SYNTH_69_RECORDS),
        ("70", SYNTH_70_RECORDS),
        ("71", SYNTH_71_RECORDS),
        ("72", SYNTH_72_RECORDS),
        ("73", SYNTH_73_RECORDS),
        ("74", SYNTH_74_RECORDS),
        ("75", SYNTH_75_RECORDS),
        ("76", SYNTH_76_RECORDS),
        ("77", SYNTH_77_RECORDS),
        ("78", SYNTH_78_RECORDS),
        ("79", SYNTH_79_RECORDS),
        ("80", SYNTH_80_RECORDS),
        ("81", SYNTH_81_RECORDS),
        ("82", SYNTH_82_RECORDS),
        ("83", SYNTH_83_RECORDS),
        ("84", SYNTH_84_RECORDS),
        ("85", SYNTH_85_RECORDS),
        ("86", SYNTH_86_RECORDS),
        ("87", SYNTH_87_RECORDS),
        ("88", SYNTH_88_RECORDS),
        ("89", SYNTH_89_RECORDS),
        ("90", SYNTH_90_RECORDS),
        ("91", SYNTH_91_RECORDS),
        ("92", SYNTH_92_RECORDS),
        ("93", SYNTH_93_RECORDS),
        ("94", SYNTH_94_RECORDS),
        ("95", SYNTH_95_RECORDS),
        ("96", SYNTH_96_RECORDS),
        ("134", SYNTH_134_RECORDS),
        ("136", SYNTH_136_RECORDS),
        ("137", SYNTH_137_RECORDS),
        ("139", SYNTH_139_RECORDS),
        ("147", SYNTH_147_RECORDS),
        ("148", SYNTH_148_RECORDS),
        ("157", SYNTH_157_RECORDS),
        ("159", SYNTH_159_RECORDS),
        ("162", SYNTH_162_RECORDS),
        ("164", SYNTH_164_RECORDS),
        ("167", SYNTH_167_RECORDS),
        ("169", SYNTH_169_RECORDS),
        ("172", SYNTH_172_RECORDS),
        ("174", SYNTH_174_RECORDS),
        ("175", SYNTH_175_RECORDS),
        ("176", SYNTH_176_RECORDS),
        ("177", SYNTH_177_RECORDS),
        ("178", SYNTH_178_RECORDS),
        ("179", SYNTH_179_RECORDS),
        ("180", SYNTH_180_RECORDS),
        ("181", SYNTH_181_RECORDS),
        ("182", SYNTH_182_RECORDS),
        ("183", SYNTH_183_RECORDS),
        ("184", SYNTH_184_RECORDS),
        ("186", SYNTH_186_RECORDS),
        ("188", SYNTH_188_RECORDS),
        ("189", SYNTH_189_RECORDS),
        ("190", SYNTH_190_RECORDS),
        ("192", SYNTH_192_RECORDS),
        ("193", SYNTH_193_RECORDS),
        ("195", SYNTH_195_RECORDS),
        ("196", SYNTH_196_RECORDS),
        ("197", SYNTH_197_RECORDS),
        ("198", SYNTH_198_RECORDS),
        ("199", SYNTH_199_RECORDS),
        ("200", SYNTH_200_RECORDS),
        ("201", SYNTH_201_RECORDS),
        ("202", SYNTH_202_RECORDS),
        ("204", SYNTH_204_RECORDS),
        ("206", SYNTH_206_RECORDS),
        ("207", SYNTH_207_RECORDS),
        ("208", SYNTH_208_RECORDS),
        ("209", SYNTH_209_RECORDS),
        ("210", SYNTH_210_RECORDS),
        ("211", SYNTH_211_RECORDS),
        ("212", SYNTH_212_RECORDS),
        ("213", SYNTH_213_RECORDS),
        ("214", SYNTH_214_RECORDS),
        ("217", SYNTH_217_RECORDS),
        ("219", SYNTH_219_RECORDS),
        ("220", SYNTH_220_RECORDS),
        ("218", SYNTH_218_RECORDS),
        ("222", SYNTH_222_RECORDS),
        ("225", SYNTH_225_RECORDS),
        ("226", SYNTH_226_RECORDS),
        ("227", SYNTH_227_RECORDS),
        ("228", SYNTH_228_RECORDS),
        ("229", SYNTH_229_RECORDS),
        ("230", SYNTH_230_RECORDS),
        ("232", SYNTH_232_RECORDS),
        ("233", SYNTH_233_RECORDS),
        ("234", SYNTH_234_RECORDS),
        ("235", SYNTH_235_RECORDS),
        ("236", SYNTH_236_RECORDS),
        ("237", SYNTH_237_RECORDS),
        ("239", SYNTH_239_RECORDS),
        ("240", SYNTH_240_RECORDS),
        ("241", SYNTH_241_RECORDS),
        ("243", SYNTH_243_RECORDS),
        ("245", SYNTH_245_RECORDS),
        ("246", SYNTH_246_RECORDS),
        ("249", SYNTH_249_RECORDS),
        ("250", SYNTH_250_RECORDS),
        ("251", SYNTH_251_RECORDS),
        ("252", SYNTH_252_RECORDS),
        ("253", SYNTH_253_RECORDS),
        ("255", SYNTH_255_RECORDS),
        ("256", SYNTH_256_RECORDS),
        ("260", SYNTH_260_RECORDS),
        ("261", SYNTH_261_RECORDS),
        ("262", SYNTH_262_RECORDS),
        ("263", SYNTH_263_RECORDS),
        ("266", SYNTH_266_RECORDS),
        ("267", SYNTH_267_RECORDS),
        ("268", SYNTH_268_RECORDS),
        ("269", SYNTH_269_RECORDS),
        ("270", SYNTH_270_RECORDS),
        ("271", SYNTH_271_RECORDS),
        ("272", SYNTH_272_RECORDS),
        ("274", SYNTH_274_RECORDS),
        ("275", SYNTH_275_RECORDS),
        ("278", SYNTH_278_RECORDS),
        ("285", SYNTH_285_RECORDS),
        ("286", SYNTH_286_RECORDS),
        ("287", SYNTH_287_RECORDS),
        ("289", SYNTH_289_RECORDS),
        ("290", SYNTH_290_RECORDS),
        ("291", SYNTH_291_RECORDS),
        ("294", SYNTH_294_RECORDS),
    ] {
        let (_, records) = sets
            .iter()
            .find(|(found, _)| found == number)
            .expect("the protected synthesized split must remain present");
        assert_eq!(records.len(), expected, "synth-{number}: stable split size");
    }
}

/// Keep regeneration and validation together so parallel tests cannot read
/// the specification export while it is being rewritten.
#[test]
fn the_spec_dataset_matches_the_document() {
    let rendered = render_jsonl(spec_records());
    let output = "dataset/nucleoid.spec.jsonl";
    let path = path(output);

    if std::env::var_os("UPDATE_DATASET").is_some() {
        fs::write(&path, &rendered).unwrap_or_else(|error| {
            panic!("{output} cannot be regenerated from nucleoid.spec.md: {error}")
        });
    }

    let committed = fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("{output} cannot be read: {error}"));
    assert_eq!(
        committed.replace("\r\n", "\n"),
        rendered,
        "{output} differs from nucleoid.spec.md; regenerate with \
         UPDATE_DATASET=1 cargo test --test dataset"
    );
    check_record_fields(&parse_jsonl::<Record>(&committed, &path), "spec");
}

fn check_record_fields(records: &[Record], prefix: &str) {
    assert!(!records.is_empty(), "{prefix}: dataset must not be empty");
    for (index, record) in records.iter().enumerate() {
        let id = &record.id;
        assert_eq!(
            *id,
            format!("{prefix}-{:04}", index + 1),
            "{prefix}: stable record id"
        );
        assert!(
            !record.description.trim().is_empty(),
            "{id}: description must not be empty"
        );
        assert!(
            !record.code.trim().is_empty(),
            "{id}: program must not be empty"
        );
        if let Some(expected) = &record.returns {
            serde_json::from_str::<serde_json::Value>(expected)
                .unwrap_or_else(|error| panic!("{id}: return must be JSON: {error}"));
        }
    }
}

/// Every normative specification record must parse. Synthesized records are
/// training data and deliberately do not participate in runtime testing.
#[test]
fn every_spec_record_is_nucleoid() {
    let mut records = 0;
    for case in common::cases(SPEC_DOCUMENT) {
        let code = code(&case);

        if let Err(error) = Runtime::check(&code) {
            panic!("{} does not parse: {error}\n{code}", case.title);
        }

        records += 1;
    }

    // Two empty specification representations would agree and prove nothing.
    assert_eq!(
        records, SPEC_RECORDS,
        "update the specification case count deliberately when one is added"
    );
}

fn spec_records() -> Vec<Record> {
    common::cases(SPEC_DOCUMENT)
        .iter()
        .enumerate()
        .map(|(index, case)| Record {
            id: format!("spec-{:04}", index + 1),
            description: case.title.clone(),
            code: code(case),
            returns: case.expected.clone(),
        })
        .collect()
}

fn render_jsonl<T: Serialize>(records: impl IntoIterator<Item = T>) -> String {
    let mut out = String::new();

    for record in records {
        out.push_str(&serde_json::to_string(&record).expect("a record serialises"));
        out.push('\n');
    }

    out
}

fn synthesized_sets() -> Vec<(String, Vec<Record>)> {
    let mut files: Vec<_> = fs::read_dir(path("dataset"))
        .expect("dataset/ must be readable")
        .map(|entry| {
            entry
                .expect("a dataset directory entry must be readable")
                .path()
        })
        .filter(|file| {
            file.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("nucleoid.synth.") && name.ends_with(".jsonl"))
        })
        .collect();
    files.sort();
    files
        .into_iter()
        .map(|file| {
            let number = file
                .file_stem()
                .and_then(|stem| stem.to_str())
                .and_then(|stem| stem.strip_prefix("nucleoid.synth."))
                .expect("synthesized JSONL has a numbered filename")
                .to_string();
            assert!(
                !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit()),
                "{}: synthesized dataset identifiers must be numbered",
                file.display()
            );
            (number, read_jsonl(&file))
        })
        .collect()
}

fn read_jsonl<T: DeserializeOwned>(file: &Path) -> Vec<T> {
    let source = fs::read_to_string(file)
        .unwrap_or_else(|error| panic!("{} cannot be read: {error}", file.display()));
    parse_jsonl(&source, file)
}

fn parse_jsonl<T: DeserializeOwned>(source: &str, file: &Path) -> Vec<T> {
    source
        .lines()
        .enumerate()
        .map(|(index, line)| {
            serde_json::from_str(line).unwrap_or_else(|error| {
                panic!(
                    "{}:{}: invalid JSONL record: {error}",
                    file.display(),
                    index + 1
                )
            })
        })
        .collect()
}

#[test]
fn jsonl_records_accept_crlf_and_preserve_fields() {
    let source = concat!(
        r#"{"id":"synth-01-0001","description":"a nullable return","code":"i = 1\ni","return":null}"#,
        "\r\n",
        r#"{"id":"synth-01-0002","description":"a JSON return","code":"i = 2\ni","return":"2"}"#,
        "\r\n",
    );
    let records = parse_jsonl::<Record>(source, Path::new("nucleoid.synth.01.jsonl"));

    assert_eq!(records.len(), 2);
    check_record_fields(&records, "synth-01");
    assert_eq!(records[0].code, "i = 1\ni");
    assert!(records[0].returns.is_none());
    assert_eq!(records[1].returns.as_deref(), Some("2"));
}

#[test]
#[should_panic(expected = "blank.jsonl:2: invalid JSONL record")]
fn jsonl_records_reject_blank_lines_with_context() {
    parse_jsonl::<u8>("1\n \t\n2\n", Path::new("blank.jsonl"));
}

#[test]
#[should_panic(expected = "malformed.jsonl:2: invalid JSONL record")]
fn jsonl_records_reject_invalid_json_with_context() {
    parse_jsonl::<u8>("1\nnot JSON\n", Path::new("malformed.jsonl"));
}

#[test]
#[should_panic(expected = "unknown.jsonl:1: invalid JSONL record: unknown field `extra`")]
fn jsonl_records_reject_unknown_fields_with_context() {
    parse_jsonl::<Record>(
        r#"{"id":"spec-0001","description":"a record","code":"i = 1","return":null,"extra":true}"#,
        Path::new("unknown.jsonl"),
    );
}

#[test]
#[should_panic(expected = "synth-02: stable record id")]
fn record_fields_reject_ids_from_another_synthesized_file() {
    let records = parse_jsonl::<Record>(
        r#"{"id":"synth-01-0001","description":"a record","code":"i = 1","return":null}"#,
        Path::new("nucleoid.synth.02.jsonl"),
    );
    check_record_fields(&records, "synth-02");
}

/// The program as the suites run it, without the comment that titles it — that
/// comment becomes the `description` field, and a model trained on this should
/// not learn to write it back.
fn code(case: &common::Case) -> String {
    let mut lines: Vec<&str> = case.source.lines().collect();

    // The same line `cases` took the title from.
    if let Some(position) = lines.iter().position(|line| line.trim().starts_with('#')) {
        lines.remove(position);
    }

    lines.join("\n").trim().to_string()
}

fn path(relative: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(relative)
}
