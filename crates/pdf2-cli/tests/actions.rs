//! `pdf2 links` and `pdf2 open-action` over the generated actions fixture.

use std::path::PathBuf;
use std::process::{Command, Output};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/actions.pdf")
}

#[test]
fn links_reports_every_action_type_in_text_and_json() {
    let file = fixture();
    let output = binary()
        .args(["links", file.to_str().expect("path")])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    let text = stdout(&output);
    for expected in [
        "page 1: gotor remote.pdf page 3 (fitHorizontally) new-window 5 0 rect [0, 0, 10, 10] contents: remote",
        "page 1: launch launch.bin 6 0 rect [10, 0, 20, 10] contents: launch",
        "page 1: thread article.pdf thread-7 7 0 rect [20, 0, 30, 10] contents: thread",
        "page 1: show Field.A,Field.B 8 0 rect [30, 0, 40, 10] contents: fields",
        "page 1: named LastPage 9 0 rect [40, 0, 50, 10] contents: named",
    ] {
        assert!(text.contains(expected), "missing {expected:?} in:\n{text}");
    }

    let output = binary()
        .args(["links", file.to_str().expect("path"), "--json"])
        .output()
        .expect("spawn");
    assert!(output.status.success());
    let json = stdout(&output);
    for expected in [
        "\"action\":\"gotor\",\"target\":\"remote.pdf\",\"file\":\"remote.pdf\",\"page\":3,\"kind\":\"fitHorizontally\",\"name\":null,\"newWindow\":true",
        "\"action\":\"launch\",\"target\":\"launch.bin\",\"file\":\"launch.bin\"",
        "\"action\":\"thread\",\"target\":\"article.pdf\",\"file\":\"article.pdf\",\"thread\":\"thread-7\"",
        "\"action\":\"hide\",\"target\":null,\"fields\":[\"Field.A\",\"Field.B\"],\"hidden\":false",
        "\"action\":\"named\",\"target\":\"LastPage\",\"name\":\"LastPage\"",
    ] {
        assert!(json.contains(expected), "missing {expected:?} in:\n{json}");
    }
}

#[test]
fn open_action_reports_a_named_action_in_text_and_json() {
    let file = fixture();
    let output = binary()
        .args(["open-action", file.to_str().expect("path")])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    assert_eq!(stdout(&output).trim(), "named NextPage");

    let output = binary()
        .args(["open-action", file.to_str().expect("path"), "--json"])
        .output()
        .expect("spawn");
    assert!(output.status.success());
    let json = stdout(&output);
    assert!(
        json.contains(
            "\"openAction\":{\"action\":\"named\",\"target\":\"NextPage\",\"name\":\"NextPage\"}"
        ),
        "{json}"
    );
}
