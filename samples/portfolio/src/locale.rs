//! English and German resources and formatting for the portfolio fixture.

#[derive(Clone, Copy, Default)]
pub(crate) enum Locale {
    #[default]
    English,
    German,
}

impl Locale {
    /// Use English when the picker returns an unknown tag.
    pub(crate) fn from_tag(tag: &str) -> Self {
        match tag {
            "de-DE" => Self::German,
            _ => Self::English,
        }
    }

    /// Supply the language tag for the renderer.
    pub(crate) fn tag(self) -> &'static str {
        self.text("en-US", "de-DE")
    }

    /// Select the matching resource.
    pub(crate) fn text(self, english: &'static str, german: &'static str) -> &'static str {
        match self {
            Self::English => english,
            Self::German => german,
        }
    }

    pub(crate) fn number(self, value: u32) -> String {
        // These positive fixture values use grouping in both locales.
        let digits = value.to_string();
        let separator = self.text(",", ".");
        let mut output = String::new();
        for (index, digit) in digits.chars().enumerate() {
            if index > 0 && (digits.len() - index).is_multiple_of(3) {
                output.push_str(separator);
            }
            output.push(digit);
        }
        output
    }

    /// Format whole cents without rounding errors.
    pub(crate) fn usd(self, cents: u32) -> String {
        let whole = self.number(cents / 100);
        let fraction = cents % 100;
        match self {
            Self::English => format!("${whole}.{fraction:02}"),
            Self::German => format!("{whole},{fraction:02}\u{a0}$"),
        }
    }

    /// Use the local order of month and day.
    pub(crate) fn date(self, year: u16, month: u8, day: u8) -> String {
        match self {
            Self::English => format!("{month:02}/{day:02}/{year}"),
            Self::German => format!("{day:02}.{month:02}.{year}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Locale;

    #[test]
    fn formats_both_locales_and_falls_back_to_english() {
        let en = Locale::from_tag("unknown");
        assert_eq!(en.tag(), "en-US");
        assert_eq!(en.text("Holdings", "Bestände"), "Holdings");
        assert_eq!(en.date(2025, 1, 18), "01/18/2025");
        assert_eq!(en.number(1234), "1,234");
        assert_eq!(en.usd(123456), "$1,234.56");
        let de = Locale::from_tag("de-DE");
        assert_eq!(de.text("Holdings", "Bestände"), "Bestände");
        assert_eq!(de.date(2025, 1, 18), "18.01.2025");
        assert_eq!(de.number(1234), "1.234");
        assert_eq!(de.usd(123456), "1.234,56\u{a0}$");
    }
}
