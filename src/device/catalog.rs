//! Family recognition is descriptive only. Elevation requires a separate exact profile.
use super::Provider;

struct Family {
    names: &'static [&'static str],
    series: &'static str,
    tokens: &'static [&'static str],
    codes: &'static [&'static str],
}
const ACER: &[&str] = &["ACER", "ACER INC.", "ACER INCORPORATED"];
const ASUS: &[&str] = &["ASUS", "ASUSTEK COMPUTER INC.", "ASUSTEK COMPUTER INC"];
const FAMILIES: &[Family] = &[
    Family { names: ACER, series: "Predator Helios", tokens: &["HELIOS"], codes: &["PH", "PHN"] },
    Family { names: ACER, series: "Predator Triton", tokens: &["TRITON"], codes: &["PT", "PTX"] },
    Family { names: ACER, series: "Nitro", tokens: &["NITRO"], codes: &["AN", "ANV"] },
    Family { names: ACER, series: "Predator", tokens: &["PREDATOR"], codes: &[] },
    Family { names: ASUS, series: "ROG", tokens: &["ROG", "ZEPHYRUS", "STRIX"], codes: &[] },
    Family { names: ASUS, series: "TUF Gaming", tokens: &["TUF"], codes: &[] },
    Family { names: &["LENOVO"], series: "Legion", tokens: &["LEGION"], codes: &[] },
    Family { names: &["LENOVO"], series: "LOQ", tokens: &["LOQ"], codes: &[] },
    Family { names: &["HP", "HEWLETT-PACKARD"], series: "OMEN", tokens: &["OMEN"], codes: &[] },
    Family { names: &["HP", "HEWLETT-PACKARD"], series: "Victus", tokens: &["VICTUS"], codes: &[] },
    Family { names: &["DELL INC.", "ALIENWARE"], series: "Alienware", tokens: &["ALIENWARE"], codes: &[] },
];

pub(super) fn classify(vendor: &str, model: &str, family: &str) -> (Provider, Option<&'static str>) {
    let vendor = vendor.trim().to_ascii_uppercase();
    let model = model.trim().to_ascii_uppercase();
    let acer = ACER.contains(&vendor.as_str());
    if acer && matches!(model.as_str(), "PREDATOR PT515-51" | "PT515-51") {
        return (Provider::Triton515, Some("Predator Triton"));
    }
    let words = format!("{model} {}", family.to_ascii_uppercase());
    for rule in FAMILIES {
        if !rule.names.contains(&vendor.as_str()) {
            continue;
        }
        let recognized = words.split(|c: char| !c.is_ascii_alphanumeric()).any(|word| {
            rule.tokens.contains(&word)
                || rule.codes.iter().any(|prefix| {
                    word.strip_prefix(prefix).is_some_and(|digits| {
                        (2..=4).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit())
                    })
                })
        });
        if recognized {
            return (if acer { Provider::AcerProbe } else { Provider::Windows }, Some(rule.series));
        }
    }
    (Provider::Windows, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn family_does_not_grant_control() {
        for (vendor, model, family, series) in [
            ("Acer", "AN515-58", "", "Nitro"),
            ("ACER", "PHN16-71", "", "Predator Helios"),
            ("Acer", "PT515-52", "", "Predator Triton"),
            ("Acer", "Predator", "", "Predator"),
            ("ASUSTeK COMPUTER INC.", "ASUS TUF Gaming F15", "", "TUF Gaming"),
            ("ASUS", "ROG Zephyrus G14", "", "ROG"),
            ("LENOVO", "82XX", "Legion 5", "Legion"),
            ("HP", "Victus by HP", "", "Victus"),
            ("Dell Inc.", "Alienware x16", "", "Alienware"),
        ] {
            let (provider, found) = classify(vendor, model, family);
            assert_eq!(found, Some(series));
            assert_eq!(
                provider,
                if vendor.eq_ignore_ascii_case("acer") { Provider::AcerProbe } else { Provider::Windows }
            );
        }
        for m in ["Nitrogen", "NOTPREDATOR", "PT515-51 extra", "PT515-51A", "PT515-051", "PT515_51", ""] {
            assert_ne!(classify("Acer", m, "Predator PT515-51").0, Provider::Triton515);
        }
        assert_eq!(classify("Other", "PT515-51", "Acer"), (Provider::Windows, None));
        assert_eq!(classify("Acer", "Nitrogen", ""), (Provider::Windows, None));
    }
}
