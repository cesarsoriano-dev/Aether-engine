use aether_protocol::{
    ClockFormat, RegionalFormatSettings, TemperatureUnit, UiLanguage, WeekStartDay,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EffectiveRegionalFormat {
    pub time_format: ClockFormat,
    pub temp_unit: TemperatureUnit,
    pub week_start: WeekStartDay,
}

#[must_use]
pub const fn default_regional_for_language(language: UiLanguage) -> EffectiveRegionalFormat {
    match language {
        UiLanguage::En => EffectiveRegionalFormat {
            time_format: ClockFormat::Hour12,
            temp_unit: TemperatureUnit::Fahrenheit,
            week_start: WeekStartDay::Sunday,
        },
        UiLanguage::EsLatam
        | UiLanguage::EsSpain
        | UiLanguage::Qu
        | UiLanguage::De
        | UiLanguage::Pt
        | UiLanguage::Fr
        | UiLanguage::It
        | UiLanguage::Ja
        | UiLanguage::ZhCn
        | UiLanguage::Ko
        | UiLanguage::Ru
        | UiLanguage::Pl
        | UiLanguage::Tr
        | UiLanguage::Ar => EffectiveRegionalFormat {
            time_format: ClockFormat::Hour24,
            temp_unit: TemperatureUnit::Celsius,
            week_start: WeekStartDay::Monday,
        },
    }
}

#[must_use]
pub fn resolve_regional_format(
    language: UiLanguage,
    overrides: RegionalFormatSettings,
) -> EffectiveRegionalFormat {
    let base = default_regional_for_language(language);
    EffectiveRegionalFormat {
        time_format: overrides.time_format.unwrap_or(base.time_format),
        temp_unit: overrides.temp_unit.unwrap_or(base.temp_unit),
        week_start: overrides.week_start.unwrap_or(base.week_start),
    }
}

#[must_use]
pub fn celsius_to_fahrenheit(temp_c: f64) -> f64 {
    (temp_c * 9.0 / 5.0) + 32.0
}

#[must_use]
pub fn format_temperature(temp_c: f64, unit: TemperatureUnit) -> String {
    match unit {
        TemperatureUnit::Celsius => format!("{:.0}°C", temp_c.round()),
        TemperatureUnit::Fahrenheit => format!("{:.0}°F", celsius_to_fahrenheit(temp_c).round()),
    }
}

#[must_use]
pub fn reorder_weekday_labels<'a>(
    monday_first: &'a [&'a str; 7],
    week_start: WeekStartDay,
) -> [&'a str; 7] {
    match week_start {
        WeekStartDay::Monday => *monday_first,
        WeekStartDay::Sunday => [
            monday_first[6],
            monday_first[0],
            monday_first[1],
            monday_first[2],
            monday_first[3],
            monday_first[4],
            monday_first[5],
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_smart_defaults_for_english_and_spanish() {
        let en = resolve_regional_format(UiLanguage::En, RegionalFormatSettings::default());
        assert_eq!(en.time_format, ClockFormat::Hour12);
        assert_eq!(en.temp_unit, TemperatureUnit::Fahrenheit);
        assert_eq!(en.week_start, WeekStartDay::Sunday);

        let es = resolve_regional_format(UiLanguage::EsLatam, RegionalFormatSettings::default());
        assert_eq!(es.time_format, ClockFormat::Hour24);
        assert_eq!(es.temp_unit, TemperatureUnit::Celsius);
        assert_eq!(es.week_start, WeekStartDay::Monday);

        let overridden = resolve_regional_format(
            UiLanguage::En,
            RegionalFormatSettings {
                time_format: Some(ClockFormat::Hour24),
                temp_unit: Some(TemperatureUnit::Celsius),
                week_start: None,
            },
        );
        assert_eq!(overridden.time_format, ClockFormat::Hour24);
        assert_eq!(overridden.temp_unit, TemperatureUnit::Celsius);
        assert_eq!(overridden.week_start, WeekStartDay::Sunday);
    }

    #[test]
    fn converts_and_formats_temperatures_accurately() {
        assert_eq!(format_temperature(0.0, TemperatureUnit::Celsius), "0°C");
        assert_eq!(format_temperature(0.0, TemperatureUnit::Fahrenheit), "32°F");
        assert_eq!(
            format_temperature(100.0, TemperatureUnit::Fahrenheit),
            "212°F"
        );
        assert_eq!(
            format_temperature(20.0, TemperatureUnit::Fahrenheit),
            "68°F"
        );
    }

    #[test]
    fn reorders_weekday_headers_for_sunday_start() {
        let mon = ["M", "T", "W", "T", "F", "S", "S"];
        assert_eq!(reorder_weekday_labels(&mon, WeekStartDay::Monday), mon);
        assert_eq!(
            reorder_weekday_labels(&mon, WeekStartDay::Sunday),
            ["S", "M", "T", "W", "T", "F", "S"]
        );
    }
}
