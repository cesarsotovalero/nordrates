use std::process::Command;

fn run(arguments: &[&str]) -> (bool, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_nordrates")).args(arguments).output().unwrap();
    let text = if output.status.success() { output.stdout } else { output.stderr };
    (output.status.success(), String::from_utf8(text).unwrap())
}

const MARKET: &str = "examples/sweden.toml";
const BOOK: &str = "examples/book.toml";

#[test]
fn every_command_answers() {
    assert!(run(&["example", "market"]).1.contains("[quotes]"));
    assert!(run(&["example", "book"]).1.contains("[[bond]]"));
    assert!(run(&["curves", MARKET]).1.contains("Forward"));
    assert!(run(&["price", MARKET, BOOK]).1.contains("SCBC 152"));
    let (_, mortgage) = run(&[
        "mortgage",
        "--amount",
        "3000000",
        "--rate",
        "3.91",
        "--from",
        "2023-10-31",
        "--until",
        "2028-10-31",
        "--leave",
        "2027-06-30",
        "--change",
        "-1.5",
    ]);
    assert!(mortgage.contains("applies to this loan"), "{mortgage}");
}

#[test]
fn json_has_the_same_numbers() {
    let (_, text) = run(&["price", MARKET, BOOK, "--json"]);
    let report: serde_json::Value = serde_json::from_str(&text).unwrap();
    let positions = report["positions"].as_array().unwrap();
    let sum: f64 = positions.iter().map(|position| position["value"].as_f64().unwrap()).sum();
    assert!((sum - report["value"].as_f64().unwrap()).abs() < 1e-3);
    assert!(run(&["curves", MARKET, "--json"]).1.starts_with('['));
}

#[test]
fn a_missing_file_is_named() {
    let (fine, text) = run(&["price", "nothing.toml", BOOK]);
    assert!(!fine && text.starts_with("can't read nothing.toml"), "{text}");
}
