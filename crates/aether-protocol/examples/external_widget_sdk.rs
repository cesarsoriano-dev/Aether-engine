use aether_protocol::{
    AETHER_IPC_SDK_VERSION, DeclarativeWidgetPayload, HexColor, ProtocolError, WidgetElement,
    WidgetId, decode_widget_ndjson, encode_widget_ndjson,
};

fn main() -> Result<(), ProtocolError> {
    let widget = DeclarativeWidgetPayload {
        sdk_version: AETHER_IPC_SDK_VERSION,
        id: WidgetId::new("ci-status")?,
        title: "CI Runner".to_owned(),
        elements: vec![
            WidgetElement::Metric {
                label: "Load".to_owned(),
                value: "1.42".to_owned(),
                unit: Some("avg".to_owned()),
                accent: Some(HexColor::new("#7aa2f7")?),
            },
            WidgetElement::Sparkline {
                label: Some("History".to_owned()),
                samples: vec![20, 35, 28, 44, 52, 41],
                accent: None,
            },
            WidgetElement::ActionButton {
                label: "Retry".to_owned(),
                action_id: "ci:retry".to_owned(),
                accent: None,
            },
        ],
        tooltip: Some("External declarative widget example".to_owned()),
    };

    let frame = encode_widget_ndjson(&widget)?;
    let _verified = decode_widget_ndjson(&frame)?;
    print!("{frame}");
    Ok(())
}
