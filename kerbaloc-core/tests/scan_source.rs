use kerbaloc_core::{doctor, pack, scan};

#[test]
fn source_scan_recovers_dictionary_and_returns_file_diagnostics() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("GameData/Example/dictionary.cfg");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, "Localization\n{\nen-us\n{\n#test = Hello\n}\n").unwrap();
    let report = scan::scan_gamedata_report(dir.path());
    assert_eq!(report.units.len(), 1);
    assert_eq!(report.units[0].entries["#test"], "Hello");
    assert_eq!(report.source_diagnostics.len(), 1);
    assert_eq!(report.source_diagnostics[0].file, file);
    assert_eq!(
        scan::scan_gamedata(dir.path())[0].source_hash,
        report.units[0].source_hash
    );
}

#[test]
fn doctor_also_checks_recoverable_game_owned_input() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("GameData/Example/dictionary.cfg");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, "Localization { en-us {\n#test = 한국어\n}").unwrap();
    let pollution = doctor::detect_pollution(dir.path());
    assert_eq!(pollution.len(), 1);
    assert_eq!(pollution[0].korean_values, 1);
}

#[test]
fn output_pack_validation_still_rejects_missing_braces() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("Localization")).unwrap();
    std::fs::write(
        dir.path().join("pack.json"),
        r##"{
        "schema":"kerbaloc/pack@1", "mod_id":"Example", "lang":"ko",
        "variant_id":"test", "model":"test", "keys_target":1,
        "keys_translated":1, "src_sha256":"v1:sha256:test"
    }"##,
    )
    .unwrap();
    std::fs::write(
        dir.path().join("Localization/ko.cfg"),
        "Localization { ko {\n#test = 번역\n}",
    )
    .unwrap();
    let result = pack::validate_pack(dir.path(), None);
    assert!(
        result
            .errors
            .iter()
            .any(|error| error.contains("중괄호") || error.contains("CFG")),
        "{:?}",
        result.errors
    );
}
