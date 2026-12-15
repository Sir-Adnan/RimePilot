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
    pub(super) products: &'static [&'static str],
}

pub(crate) const TRITON: &str = "acer-pt515-51";
// Inventory aliases never select a controller. Keep the privileged profile explicit.
macro_rules! inventory {
    (acer, $series:literal, $id:literal, $prefix:literal, $code:literal) => {
        Profile {
            id: concat!("acer-", $id),
            vendor: ACER,
            products: &[concat!($prefix, " ", $code), $code],
            series: $series,
            provider: Provider::AcerProbe,
        }
    };
    (asus, $series:literal, $id:literal, $prefix:literal, $code:literal) => {
        Profile {
            id: concat!("asus-", $id),
            vendor: ASUS,
            products: &[concat!($prefix, " ", $code, "_", $code), $code],
            series: $series,
            provider: Provider::AsusInventory,
        }
    };
}

pub(super) const MODELS: &[Profile] = &[
    Profile {
        id: TRITON,
        vendor: ACER,
        products: &["PREDATOR PT515-51", "PT515-51"],
        series: "Predator Triton",
        provider: Provider::Triton515,
    },
    inventory!(acer, "Predator Triton", "pt516-52s", "Predator", "PT516-52S"),
    inventory!(acer, "Predator Triton", "pt315-53", "Predator", "PT315-53"),
    inventory!(acer, "Predator Triton", "pt515-52", "Predator", "PT515-52"),
    inventory!(acer, "Predator Triton", "pt14-51", "Predator", "PT14-51"),
    inventory!(acer, "Predator Helios", "ph315-55", "Predator", "PH315-55"),
    inventory!(acer, "Predator Helios", "ph317-55", "Predator", "PH317-55"),
    inventory!(acer, "Predator Helios", "ph18-72", "Predator", "PH18-72"),
    inventory!(acer, "Predator Helios", "ph315-53", "Predator", "PH315-53"),
    inventory!(acer, "Predator Helios", "ph315-54", "Predator", "PH315-54"),
    inventory!(acer, "Predator Helios", "ph16-71", "Predator", "PH16-71"),
    inventory!(acer, "Predator Helios", "ph16-72", "Predator", "PH16-72"),
    inventory!(acer, "Predator Helios", "ph18-71", "Predator", "PH18-71"),
    inventory!(acer, "Predator Helios Neo", "phn18-71", "Predator", "PHN18-71"),
    inventory!(acer, "Predator Helios Neo", "phn16-71", "Predator", "PHN16-71"),
    inventory!(acer, "Predator Helios Neo", "phn16-72", "Predator", "PHN16-72"),
    inventory!(acer, "Nitro", "an515-45", "Nitro", "AN515-45"),
    inventory!(acer, "Nitro", "an517-55", "Nitro", "AN517-55"),
    inventory!(acer, "Nitro", "an16-51", "Nitro", "AN16-51"),
    inventory!(acer, "Nitro", "an16-41", "Nitro", "AN16-41"),
    inventory!(acer, "Nitro", "an515-57", "Nitro", "AN515-57"),
    inventory!(acer, "Nitro", "an515-58", "Nitro", "AN515-58"),
    inventory!(acer, "Nitro", "an517-54", "Nitro", "AN517-54"),
    inventory!(acer, "Nitro V", "anv15-41", "Nitro", "ANV15-41"),
    inventory!(acer, "Nitro V", "anv15-51", "Nitro", "ANV15-51"),
    inventory!(asus, "ROG Zephyrus", "ga403ui", "ROG Zephyrus G14", "GA403UI"),
    inventory!(asus, "ROG Zephyrus", "ga402rj", "ROG Zephyrus G14", "GA402RJ"),
    inventory!(asus, "ROG Zephyrus", "ga402xv", "ROG Zephyrus G14", "GA402XV"),
    inventory!(asus, "ROG Zephyrus", "ga403uv", "ROG Zephyrus G14", "GA403UV"),
    inventory!(asus, "ROG Zephyrus", "gu605mi", "ROG Zephyrus G16", "GU605MI"),
    inventory!(asus, "ROG Strix", "g614ji", "ROG Strix", "G614JI"),
    inventory!(asus, "ROG Strix", "g614jv", "ROG Strix", "G614JV"),
    inventory!(asus, "ROG Strix", "g834jy", "ROG Strix", "G834JY"),
    inventory!(asus, "TUF Gaming", "fx507zi4", "ASUS TUF Gaming F15", "FX507ZI4"),
    inventory!(asus, "TUF Gaming", "fa507xi", "ASUS TUF Gaming A15", "FA507XI"),
    inventory!(asus, "TUF Gaming", "fx507zm", "ASUS TUF Gaming F15", "FX507ZM"),
    inventory!(asus, "TUF Gaming", "fx507vv", "ASUS TUF Gaming F15", "FX507VV"),
    inventory!(asus, "TUF Gaming", "fa507nv", "ASUS TUF Gaming A15", "FA507NV"),
    inventory!(asus, "TUF Gaming", "fa617ns", "ASUS TUF Gaming A16", "FA617NS"),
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
            assert_eq!(p.id.split_once('-').unwrap().1, p.products[1].to_ascii_lowercase());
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
