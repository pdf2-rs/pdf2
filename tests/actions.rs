//! Link and `/OpenAction` action types (§12.6): `/GoToR`, `/Launch`,
//! `/Thread`, `/Hide` and `/Named` parsed with their structured fields, plus
//! the malformed/unknown fallbacks.

use pdf2::{Action, DestinationKind, Document, Error, LinkAction, RemoteDestination};

const FIXTURE: &[u8] = include_bytes!("fixtures/actions.pdf");

fn pdf(objects: &[&str]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
    for offset in &offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}

fn one_link(action: &str) -> Document {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [4 0 R] >>".to_owned(),
        format!("<< /Type /Annot /Subtype /Link /Rect [0 0 5 5] /A << {action} >> >>"),
    ];
    Document::open(pdf(&objects.iter().map(String::as_str).collect::<Vec<_>>())).expect("opens")
}

fn only_action(document: &Document) -> Action {
    let page = document.page(0).expect("page");
    let links = document.link_actions_on(&page).expect("links");
    assert_eq!(links.len(), 1);
    links[0].action.clone()
}

#[test]
fn fixture_reads_all_five_action_types_and_the_named_open_action() {
    let document = Document::open(FIXTURE).expect("opens");
    assert_eq!(
        document.open_action_detail().expect("open action"),
        Some(Action::Named("NextPage".to_owned()))
    );
    let page = document.page(0).expect("page");
    let links = document.link_actions_on(&page).expect("links");
    assert_eq!(links.len(), 5);
    assert_eq!(
        links[0].action,
        Action::GoToR {
            file: "remote.pdf".to_owned(),
            destination: RemoteDestination {
                page: Some(2),
                kind: DestinationKind::FitHorizontally,
                name: None,
            },
            new_window: true,
        }
    );
    assert_eq!(
        links[1].action,
        Action::Launch {
            file: "launch.bin".to_owned(),
        }
    );
    assert_eq!(
        links[2].action,
        Action::Thread {
            file: Some("article.pdf".to_owned()),
            thread: Some("thread-7".to_owned()),
        }
    );
    assert_eq!(
        links[3].action,
        Action::Hide {
            fields: vec!["Field.A".to_owned(), "Field.B".to_owned()],
            hidden: false,
        }
    );
    assert_eq!(links[4].action, Action::Named("LastPage".to_owned()));
    assert_eq!(links[0].contents.as_deref(), Some("remote"));
    // Every new action type still counts as "not URI or GoTo".
    assert_eq!(document.page_link_other_count(0).expect("count"), 5);
    // The compatibility APIs keep the original three-way classification.
    assert_eq!(
        document.open_action().expect("compat open action"),
        Some(LinkAction::Other("other"))
    );
    let legacy: Vec<LinkAction> = document
        .links_on(&page)
        .expect("compat links")
        .into_iter()
        .map(|link| link.action)
        .collect();
    assert!(
        legacy
            .iter()
            .all(|action| matches!(action, LinkAction::Other("other"))),
        "structured action kinds reduce to Other(\"other\"): {legacy:?}"
    );
}

#[test]
fn goto_r_accepts_page_integers_named_destinations_and_arrays() {
    let integer = one_link("/S /GoToR /F (other.pdf) /D 4");
    assert_eq!(
        only_action(&integer),
        Action::GoToR {
            file: "other.pdf".to_owned(),
            destination: RemoteDestination {
                page: Some(4),
                kind: DestinationKind::Unknown,
                name: None,
            },
            new_window: false,
        }
    );
    let named = one_link("/S /GoToR /F (other.pdf) /D (Chapter 1)");
    assert_eq!(
        only_action(&named),
        Action::GoToR {
            file: "other.pdf".to_owned(),
            destination: RemoteDestination {
                page: None,
                kind: DestinationKind::Unknown,
                name: Some("Chapter 1".to_owned()),
            },
            new_window: false,
        }
    );
    let array = one_link("/S /GoToR /F (other.pdf) /D [0 /XYZ null null 1] /NewWindow true");
    assert_eq!(
        only_action(&array),
        Action::GoToR {
            file: "other.pdf".to_owned(),
            destination: RemoteDestination {
                page: Some(0),
                kind: DestinationKind::Xyz,
                name: None,
            },
            new_window: true,
        }
    );
}

#[test]
fn launch_and_thread_accept_optional_and_indirect_fields() {
    let launch = one_link("/S /Launch /F (app.exe)");
    assert_eq!(
        only_action(&launch),
        Action::Launch {
            file: "app.exe".to_owned(),
        }
    );
    let thread = one_link("/S /Thread /D << /I (only-thread) >>");
    assert_eq!(
        only_action(&thread),
        Action::Thread {
            file: None,
            thread: Some("only-thread".to_owned()),
        }
    );
    let direct = one_link("/S /Thread /D (plain-thread)");
    assert_eq!(
        only_action(&direct),
        Action::Thread {
            file: None,
            thread: Some("plain-thread".to_owned()),
        }
    );
}

#[test]
fn hide_defaults_to_hiding_every_field_and_accepts_one_string() {
    let all = one_link("/S /Hide");
    assert_eq!(
        only_action(&all),
        Action::Hide {
            fields: Vec::new(),
            hidden: true,
        }
    );
    let one = one_link("/S /Hide /T (Field.Only)");
    assert_eq!(
        only_action(&one),
        Action::Hide {
            fields: vec!["Field.Only".to_owned()],
            hidden: true,
        }
    );
    let show = one_link("/S /Hide /T [(A) (B)] /H false");
    assert_eq!(
        only_action(&show),
        Action::Hide {
            fields: vec!["A".to_owned(), "B".to_owned()],
            hidden: false,
        }
    );
}

#[test]
fn open_action_uses_the_same_action_parser() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OpenAction << /S /GoToR /F (start.pdf) /D [1 /Fit] >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
    ]))
    .expect("opens");
    assert_eq!(
        document.open_action_detail().expect("open action"),
        Some(Action::GoToR {
            file: "start.pdf".to_owned(),
            destination: RemoteDestination {
                page: Some(1),
                kind: DestinationKind::Fit,
                name: None,
            },
            new_window: false,
        })
    );
}

#[test]
fn compatibility_link_action_preserves_uri_goto_reasons() {
    for (document, expected) in [
        (one_link("/S /URI /URI 7"), LinkAction::Other("uri")),
        (one_link("/S /GoTo"), LinkAction::Other("goto")),
        (
            one_link("/S /JavaScript /JS (x)"),
            LinkAction::Other("other"),
        ),
        (
            one_link("/S /GoToR /F (x.pdf) /D 0"),
            LinkAction::Other("other"),
        ),
    ] {
        let page = document.page(0).expect("page");
        assert_eq!(document.links_on(&page).expect("links")[0].action, expected);
    }
}

#[test]
fn malformed_and_unknown_actions_fall_back_to_other() {
    assert_eq!(
        only_action(&one_link("/S /GoToR /D [0 /Fit]")),
        Action::Other("gotor")
    );
    assert_eq!(
        only_action(&one_link("/S /GoToR /F (x.pdf)")),
        Action::Other("gotor")
    );
    assert_eq!(
        only_action(&one_link("/S /GoToR /F (x.pdf) /D 0 /NewWindow (yes)")),
        Action::Other("gotor")
    );
    assert_eq!(
        only_action(&one_link("/S /Launch")),
        Action::Other("launch")
    );
    assert_eq!(
        only_action(&one_link("/S /Thread /F (a.pdf)")),
        Action::Other("thread")
    );
    assert_eq!(
        only_action(&one_link("/S /Hide /T 7")),
        Action::Other("hide")
    );
    assert_eq!(
        only_action(&one_link("/S /Hide /T (A) /H (yes)")),
        Action::Other("hide")
    );
    assert_eq!(only_action(&one_link("/S /Named")), Action::Other("named"));
    assert_eq!(
        only_action(&one_link("/S /Named /N (NextPage)")),
        Action::Other("named")
    );
    assert_eq!(
        only_action(&one_link("/S /JavaScript /JS (x)")),
        Action::Other("other")
    );
}

#[test]
fn hide_field_array_is_capped_before_resolution() {
    let fields = (0..4097)
        .map(|index| format!("(F{index})"))
        .collect::<Vec<_>>()
        .join(" ");
    let document = one_link(&format!("/S /Hide /T [{fields}]"));
    let page = document.page(0).expect("page");
    let error = document.links_on(&page).expect_err("over cap");
    assert!(matches!(
        error,
        Error::TooMany {
            what: "a /Hide action's /T entries",
            limit: 4096
        }
    ));
}

#[test]
fn null_action_entries_take_their_defaults() {
    // A null entry is equivalent to an absent one (7.3.9).
    let hide_null_flag = one_link("/S /Hide /T (Field.Only) /H null");
    assert_eq!(
        only_action(&hide_null_flag),
        Action::Hide {
            fields: vec!["Field.Only".to_owned()],
            hidden: true,
        }
    );
    let hide_null_fields = one_link("/S /Hide /T null /H false");
    assert_eq!(
        only_action(&hide_null_fields),
        Action::Hide {
            fields: Vec::new(),
            hidden: false,
        }
    );
    let null_window = one_link("/S /GoToR /F (other.pdf) /D 0 /NewWindow null");
    assert_eq!(
        only_action(&null_window),
        Action::GoToR {
            file: "other.pdf".to_owned(),
            destination: RemoteDestination {
                page: Some(0),
                kind: DestinationKind::Unknown,
                name: None,
            },
            new_window: false,
        }
    );
}
