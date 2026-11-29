use proptest::prelude::*;
use serde_json::json;
use xyn_protocol::{Response, Status};
use xyn_script::{Bindings, MAX_SOURCE_BYTES, PluginBinding, Span, lex, lower, parse};

fn inputs() -> (Response, Bindings) {
    let snapshot = Response {
        request_id: "model".into(),
        status: Status::Applied,
        revision: 0,
        result: Some(
            json!({"tracks":{"track":{"name":"Kick","effects":{},"effectChain":[]}},"routes":{}}),
        ),
        error: None,
    };
    let mut bindings = Bindings::default();
    bindings.channels.insert(2, "track".into());
    bindings.plugins.insert(
        "egg".into(),
        PluginBinding {
            plugin_id: "fixture".into(),
            manifest: None,
        },
    );
    (snapshot, bindings)
}

fn valid_span(source: &str, span: Span) -> bool {
    span.start <= span.end
        && source.is_char_boundary(span.start)
        && source.is_char_boundary(span.end)
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 96,
        failure_persistence: None,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0x5859_4e19),
        ..ProptestConfig::default()
    })]

    #[test]
    fn source_pipeline_returns_positioned_errors_for_random_and_grammar_shaped_input(
        chars in prop::collection::vec(any::<char>(), 0..=240),
        pieces in prop::collection::vec(prop::sample::select(vec![
            "Kick", "ch2 vol", "-6", "egg", "bpm", ".", "insert", "(", ")", "]",
            "\n", "1/16", "5:1", "\"🌀\\", "1e-", "0.5ms", "=", "# hi\n",
        ]), 0..=96),
    ) {
        let (snapshot, bindings) = inputs();
        for source in [chars.into_iter().collect::<String>(), pieces.join(" ")] {
            if let Err(error) = lex(&source) {
                prop_assert!(valid_span(&source, error.span));
            }
            if let Err(error) = parse(&source) {
                prop_assert!(valid_span(&source, error.span));
            }
            match lower(&source, &snapshot, &bindings, "hardening".into(), || "fresh".into()) {
                Err(error) => prop_assert!(valid_span(&source, error.span)),
                Ok(request) => prop_assert!(["project.transaction", "transport.setTempo"].contains(&request.command.as_str())),
            }
        }
    }
}

#[test]
fn lexer_parser_and_planner_accept_bounds_then_reject_one_over() {
    let source = "#".repeat(MAX_SOURCE_BYTES);
    assert!(lex(&source).is_ok());
    assert!(
        lex(&(source + "#"))
            .unwrap_err()
            .message
            .contains("source limit")
    );
    assert_eq!(lex(&"\n".repeat(1023)).unwrap().len(), 1024);
    assert!(
        lex(&"\n".repeat(1024))
            .unwrap_err()
            .message
            .contains("token limit")
    );

    let fractions = "bpm ".to_string() + &"1/2 + ".repeat(254) + "1/2\n\n\n";
    assert!(parse(&fractions).is_ok());
    assert!(
        parse(&(fractions + "\n"))
            .unwrap_err()
            .message
            .contains("token limit")
    );
    let nested = |n| format!("bpm {}120{}", "(".repeat(n), ")".repeat(n));
    assert!(parse(&nested(31)).is_ok());
    assert!(parse(&nested(32)).unwrap_err().message.contains("nesting"));

    let (snapshot, bindings) = inputs();
    let plan = |n| {
        let mut serial = 0;
        lower(
            &"Kick.insert(egg)\n".repeat(n),
            &snapshot,
            &bindings,
            "plan".into(),
            || {
                serial += 1;
                serial.to_string()
            },
        )
    };
    assert!(plan(32).is_ok());
    assert!(plan(33).unwrap_err().message.contains("statement limit"));
    let invalid = Response {
        result: Some(json!({
            "tracks":{"track":{"name":"Kick","effects":{},"effectChain":["missing"]}}, "routes":{}
        })),
        ..snapshot
    };
    assert!(
        lower(
            "Kick.insert(egg)",
            &invalid,
            &bindings,
            "plan".into(),
            String::new
        )
        .unwrap_err()
        .message
        .contains("unknown instance")
    );
}
