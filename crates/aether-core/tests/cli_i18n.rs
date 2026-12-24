use aether_core::{
    ALL_CLI_MESSAGES, ALL_UI_LANGUAGES, CliMessage, cli_text, format_profile_not_found,
    format_unknown_app_target, resolve_cli_language,
};
use aether_protocol::{IpcEvent, IpcEventPayload, UiLanguage};

#[test]
fn posix_c_and_precedence_rules_are_strict() {
    assert_eq!(
        resolve_cli_language(
            Some(UiLanguage::EsLatam),
            Some("C"),
            Some("de_DE.UTF-8"),
            Some("fr_FR.UTF-8")
        ),
        UiLanguage::En
    );
    assert_eq!(
        resolve_cli_language(
            Some(UiLanguage::Qu),
            Some("POSIX"),
            Some("es_PE.UTF-8"),
            None
        ),
        UiLanguage::En
    );
    assert_eq!(
        resolve_cli_language(
            Some(UiLanguage::De),
            Some("C.UTF-8"),
            None,
            Some("it_IT.UTF-8")
        ),
        UiLanguage::En
    );
    assert_eq!(
        resolve_cli_language(
            Some(UiLanguage::Fr),
            Some(""),
            Some("de_DE.UTF-8"),
            Some("es_ES.UTF-8")
        ),
        UiLanguage::Fr
    );
    assert_eq!(
        resolve_cli_language(None, Some(""), Some("de_DE.UTF-8"), Some("fr_FR.UTF-8")),
        UiLanguage::De
    );
    assert_eq!(
        resolve_cli_language(None, Some(""), Some(""), Some("pt_BR.UTF-8")),
        UiLanguage::Pt
    );
    assert_eq!(resolve_cli_language(None, None, None, None), UiLanguage::En);
}

#[test]
fn bcp47_and_posix_tags_normalize_to_all_8_ui_languages() {
    let cases = [
        ("es_PE.UTF-8", UiLanguage::EsLatam),
        ("es_MX.utf8", UiLanguage::EsLatam),
        ("es-419", UiLanguage::EsLatam),
        ("es", UiLanguage::EsLatam),
        ("es_ES.UTF-8@euro", UiLanguage::EsSpain),
        ("es-ES", UiLanguage::EsSpain),
        ("de_DE.UTF-8", UiLanguage::De),
        ("fr_FR.UTF-8", UiLanguage::Fr),
        ("it_IT.UTF-8", UiLanguage::It),
        ("pt_BR.UTF-8", UiLanguage::Pt),
        ("qu_PE.UTF-8", UiLanguage::Qu),
        ("quz_PE.UTF-8", UiLanguage::Qu),
        ("en_US.UTF-8", UiLanguage::En),
        ("xx_YY.UTF-8", UiLanguage::En),
    ];
    for (tag, expected) in cases {
        assert_eq!(
            resolve_cli_language(None, Some(tag), None, None),
            expected,
            "unexpected mapping for {tag}"
        );
    }
}

#[test]
fn all_cli_messages_are_non_empty_and_trimmed_across_all_8_locales() {
    for lang in ALL_UI_LANGUAGES {
        for msg in ALL_CLI_MESSAGES {
            let text = cli_text(lang, msg);
            assert!(!text.is_empty(), "empty text for {lang:?}/{msg:?}");
            assert_eq!(text, text.trim(), "untrimmed text for {lang:?}/{msg:?}");
        }
        let unknown = format_unknown_app_target(lang, "foo-bar");
        assert!(unknown.contains("'foo-bar'"));
        let not_found_mon = format_profile_not_found(lang, "abc123", false);
        assert!(not_found_mon.contains("'abc123'"));
        let not_found_game = format_profile_not_found(lang, "730", true);
        assert!(not_found_game.contains("'730'"));
    }
    assert_ne!(
        cli_text(UiLanguage::EsLatam, CliMessage::ErrNoSecondaryMonitor),
        cli_text(UiLanguage::EsSpain, CliMessage::ErrNoSecondaryMonitor)
    );
}

#[test]
fn ipc_error_code_and_json_schema_stay_invariant_across_locales()
-> Result<(), Box<dyn std::error::Error>> {
    let build_json = |lang: UiLanguage| -> Result<serde_json::Value, serde_json::Error> {
        let ev = IpcEvent::new(
            42,
            IpcEventPayload::Error {
                code: "no_secondary_monitor".to_owned(),
                message: cli_text(lang, CliMessage::ErrNoSecondaryMonitor).to_owned(),
            },
        );
        serde_json::to_value(ev)
    };

    let en = build_json(UiLanguage::En)?;
    let es = build_json(UiLanguage::EsLatam)?;
    let de = build_json(UiLanguage::De)?;

    assert_eq!(en["payload"]["type"], "error");
    assert_eq!(en["payload"]["code"], "no_secondary_monitor");
    assert_eq!(es["payload"]["code"], "no_secondary_monitor");
    assert_eq!(de["payload"]["code"], "no_secondary_monitor");
    assert_eq!(en["protocol_version"], es["protocol_version"]);
    assert_ne!(en["payload"]["message"], es["payload"]["message"]);
    assert_ne!(en["payload"]["message"], de["payload"]["message"]);
    Ok(())
}
