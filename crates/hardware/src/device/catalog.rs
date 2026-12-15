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

/// Only these complete SMBIOS names have a stable settings namespace.
/// Inventory entries are identification fixtures, never evidence of calibration.
#[derive(Clone, Copy, Debug)]
pub(super) struct Profile {
    pub id: &'static str,
    pub provider: Provider,
    pub series: &'static str,
    vendor: &'static [&'static str],
    products: &'static [&'static str],
}

pub(crate) const TRITON: &str = "acer-pt515-51";
pub(super) const MODELS: &[Profile] = &[
    Profile {
        id: TRITON,
        vendor: ACER,
        products: &["PREDATOR PT515-51", "PT515-51"],
        series: "Predator Triton",
        provider: Provider::Triton515,
    },
    Profile {
        id: "acer-pt515-52",
        vendor: ACER,
        products: &["PREDATOR PT515-52", "PT515-52"],
        series: "Predator Triton",
        provider: Provider::AcerProbe,
    },
    Profile {
        id: "acer-ph315-54",
        vendor: ACER,
        products: &["PREDATOR PH315-54", "PH315-54"],
        series: "Predator Helios",
        provider: Provider::AcerProbe,
    },
    Profile {
        id: "acer-phn16-71",
        vendor: ACER,
        products: &["PREDATOR PHN16-71", "PHN16-71"],
        series: "Predator Helios Neo",
        provider: Provider::AcerProbe,
    },
    Profile {
        id: "acer-an515-58",
        vendor: ACER,
        products: &["NITRO AN515-58", "AN515-58"],
        series: "Nitro",
        provider: Provider::AcerProbe,
    },
    Profile {
        id: "acer-anv15-51",
        vendor: ACER,
        products: &["NITRO ANV15-51", "ANV15-51"],
        series: "Nitro V",
        provider: Provider::AcerProbe,
    },
    Profile {
        id: "asus-ga402rj",
        vendor: ASUS,
        products: &["ROG ZEPHYRUS G14 GA402RJ_GA402RJ", "GA402RJ"],
        series: "ROG Zephyrus",
        provider: Provider::AsusInventory,
    },
    Profile {
        id: "asus-fx507zm",
        vendor: ASUS,
        products: &["ASUS TUF GAMING F15 FX507ZM_FX507ZM", "FX507ZM"],
        series: "TUF Gaming",
        provider: Provider::AsusInventory,
    },
];
pub(super) fn exact(vendor: &str, model: &str) -> Option<&'static Profile> {
    MODELS.iter().find(|p| {
        p.vendor.iter().any(|v| vendor.trim().eq_ignore_ascii_case(v))
            && p.products.iter().any(|m| model.trim().eq_ignore_ascii_case(m))
    })
}

pub(super) fn classify(vendor: &str, model: &str, family: &str) -> (Provider, Option<&'static str>) {
    let vendor = vendor.trim().to_ascii_uppercase();
    let model = model.trim().to_ascii_uppercase();
    let acer = ACER.contains(&vendor.as_str());
    if let Some(profile) = exact(&vendor, &model) {
        return (profile.provider, Some(profile.series));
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
            return (
                if acer {
                    Provider::AcerProbe
                } else if ASUS.contains(&vendor.as_str()) {
                    Provider::AsusInventory
                } else {
                    Provider::Windows
                },
                Some(rule.series),
            );
        }
    }
    (Provider::Windows, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn aliases_are_unique_and_safe_for_storage() {
        let mut keys = std::collections::HashSet::new();
        for p in MODELS {
            assert!(keys.insert(p.id));
            assert!(p.id.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-'));
            assert_eq!(p.provider == Provider::Triton515, p.id == TRITON);
            for vendor in p.vendor {
                for product in p.products {
                    assert_eq!(exact(vendor, &product.to_ascii_lowercase()).unwrap().id, p.id);
                    assert!(exact(vendor, &format!("{product}X")).is_none());
                    assert!(exact("other", product).is_none());
                }
            }
        }
        assert!(exact("Acer", "../PT515-51").is_none());
        assert!(exact("ASUS", "PT515-51").is_none());
    }
    #[test]
    fn family_does_not_grant_control() {
        for (vendor, model, family, series) in [
            ("Acer", "AN515-58", "", "Nitro"),
            ("ACER", "PHN16-71", "", "Predator Helios Neo"),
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
                if vendor.eq_ignore_ascii_case("acer") {
                    Provider::AcerProbe
                } else if vendor.starts_with("ASUS") {
                    Provider::AsusInventory
                } else {
                    Provider::Windows
                }
            );
        }
        for m in ["Nitrogen", "NOTPREDATOR", "PT515-51 extra", "PT515-51A", "PT515-051", "PT515_51", ""] {
            assert_ne!(classify("Acer", m, "Predator PT515-51").0, Provider::Triton515);
        }
        assert_eq!(classify("Other", "PT515-51", "Acer"), (Provider::Windows, None));
        assert_eq!(classify("Acer", "Nitrogen", ""), (Provider::Windows, None));
    }
}
