//! Identify the machine before opening a vendor interface. A family hint is never a write grant.
pub(crate) mod acer;
pub(crate) mod asus;
mod catalog;
pub(crate) fn profile_ids() -> impl Iterator<Item = &'static str> {
    catalog::MODELS.iter().map(|p| p.id)
}
pub(crate) use catalog::TRITON;
mod report;
use serde_json::{json, Value};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};

/// Firmware adapters with a validated model profile. Keep vendor encodings inside the adapter.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Provider {
    /// Original three-fan calibration and settings namespace.
    Triton515,
    /// Family identified, but the calibration and write paths have not been verified.
    AcerProbe,
    /// Windows Plug and Play inventory only. Never opens Acer WMI.
    AsusInventory,
    /// No vendor firmware queries.
    Windows,
}

/// SMBIOS names only. No serial, machine ID, path or account name.
#[derive(Clone, Debug)]
pub struct Device {
    vendor: String,
    model: String,
    family: String,
    bios_version: String,
    series: Option<&'static str>,
    /// Selects an adapter before any connection, settings restore or event subscription.
    pub provider: Provider,
}

fn bios(name: PCWSTR) -> String {
    let mut buf = [0u16; 256];
    let mut size = 512u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!("HARDWARE\\DESCRIPTION\\System\\BIOS"),
            name,
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&raw mut size),
        )
    };
    if result != ERROR_SUCCESS {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..buf.iter().position(|&n| n == 0).unwrap_or(buf.len())]).trim().to_owned()
}

impl Device {
    /// One policy for the resident host, renderer and writable process.
    /// A battery-only allowlist or a matching family never grants fan control.
    #[must_use]
    pub fn triton_controller(&self) -> bool {
        self.provider == Provider::Triton515 && self.profile_id() == Some(TRITON)
    }

    /// Two additional Nitro models may query the charge policy only.
    #[must_use]
    pub fn charge_readable(&self) -> bool {
        self.charge_candidate()
            || (self.vendor.eq_ignore_ascii_case("Acer")
                && ["Nitro AN515-57", "Nitro AN517-54"].iter().any(|name| self.model.eq_ignore_ascii_case(name))
                && self.profile_id().is_some())
    }

    /// Dedicated battery allowlist, independent of fan and GPU control.
    /// See docs/battery-care.md for the reviewed product strings.
    #[must_use]
    pub fn charge_candidate(&self) -> bool {
        self.vendor.eq_ignore_ascii_case("Acer")
            && ["Nitro AN515-58", "Nitro ANV15-51", "Predator PHN16-71"]
                .iter()
                .any(|name| self.model.eq_ignore_ascii_case(name))
            && self.profile_id().is_some()
    }

    /// Read the local machine identity. Missing metadata selects the read-only Windows path.
    #[must_use]
    pub fn detect() -> Self {
        let mut d =
            Self::resolve(bios(w!("SystemManufacturer")), bios(w!("SystemProductName")), bios(w!("SystemFamily")));
        d.bios_version = bios(w!("BIOSVersion"));
        d
    }

    fn resolve(vendor: String, model: String, family: String) -> Self {
        let (provider, series) = catalog::classify(&vendor, &model, &family);
        Self { vendor, model, family, provider, series, bios_version: String::new() }
    }

    /// A built-in key only. Neither paths nor identifiers are derived from arbitrary firmware strings.
    #[must_use]
    pub fn profile_id(&self) -> Option<&'static str> {
        catalog::exact(&self.vendor, &self.model).map(|p| p.id)
    }

    /// Only catalog data may flow to the compatibility report.
    #[must_use]
    pub fn match_level(&self) -> &'static str {
        if self.profile_id().is_some() {
            "exact"
        } else if self.series.is_some() {
            "family"
        } else {
            "unknown"
        }
    }

    /// Vendor-neutral identification for both the dashboard and diagnostics.
    #[must_use]
    pub fn info(&self, read_only: bool) -> Value {
        let provider = match self.provider {
            Provider::Triton515 => "Acer WMI · PT515-51",
            Provider::AcerProbe => "Acer · probe only",
            Provider::AsusInventory => "ASUS · Windows PnP",
            Provider::Windows => "Windows · SMBIOS",
        };
        let level = match self.provider {
            Provider::Triton515 => "profile",
            Provider::AcerProbe => "probe",
            Provider::AsusInventory => "inventory",
            Provider::Windows => "identity",
        };
        json!({"schema":1,"profileId":self.profile_id(),"match":self.match_level(),"level":level,"series":self.series,"bios":self.bios_version,"vendor":self.vendor,"model":self.model,"family":self.family,"provider":provider,
               "readonly":read_only||self.provider!=Provider::Triton515,"version":env!("CARGO_PKG_VERSION")})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn provider(v: &str, m: &str) -> Provider {
        Device::resolve(v.into(), m.into(), String::new()).provider
    }
    #[test]
    fn new_profiles_isolate_preferences_and_keep_privileges_separate() {
        let mut counts = [0; 4];
        for profile in catalog::MODELS {
            let vendor = if profile.provider == Provider::AsusInventory { "ASUSTeK COMPUTER INC." } else { "Acer" };
            let d = Device::resolve(vendor.into(), profile.products[0].into(), String::new());
            assert_eq!(d.profile_id(), Some(profile.id));
            assert_eq!(d.match_level(), "exact");
            assert_eq!(d.provider, profile.provider);
            assert_eq!(d.triton_controller(), profile.id == TRITON);
            assert_eq!(d.charge_candidate(), matches!(profile.id, "acer-an515-58" | "acer-anv15-51" | "acer-phn16-71"));
            assert_eq!(
                d.charge_readable(),
                d.charge_candidate() || matches!(profile.id, "acer-an515-57" | "acer-an517-54")
            );
            let short = Device::resolve(vendor.into(), profile.products[1].into(), String::new());
            assert!(!short.charge_readable());
            let sibling = Device::resolve(vendor.into(), format!("{} extra", profile.products[0]), String::new());
            assert_eq!(sibling.match_level(), "family");
            assert_ne!(sibling.provider, Provider::Triton515);
            assert!(!sibling.charge_readable());
            assert!(!sibling.triton_controller());
            counts[match d.provider {
                Provider::Triton515 => 0,
                Provider::AcerProbe => 1,
                Provider::AsusInventory => 2,
                Provider::Windows => 3,
            }] += 1;
        }
        assert_eq!(counts, [1, 24, 14, 0]);
    }
    #[test]
    fn charge_candidates_do_not_gain_gaming_control() {
        for model in ["Nitro AN515-58", "Nitro ANV15-51", "Predator PHN16-71"] {
            let d = Device::resolve("Acer".into(), model.into(), String::new());
            assert!(d.charge_candidate());
            assert_eq!(d.provider, Provider::AcerProbe);
        }
        for (vendor, model) in [
            ("Acer", "AN515-58"),
            ("ASUS", "Nitro AN515-58"),
            ("Acer", "Predator PT515-51"),
            ("Acer", "Nitro AN515-58 beta"),
        ] {
            assert!(!Device::resolve(vendor.into(), model.into(), String::new()).charge_candidate());
        }
    }
    #[test]
    fn report_never_grants_control_to_other_models() {
        for vendor in ["ASUS", "Acer", "Lenovo", ""] {
            let d = Device::resolve(vendor.into(), "Nitro AN515-58".into(), "Predator".into());
            let report = d.info(false);
            assert_eq!(report["readonly"], true);
            assert!(report.get("serial").is_none());
        }
        let d = Device::resolve("Acer".into(), "PT515-51".into(), String::new());
        assert_eq!(d.info(true)["readonly"], true);
        assert_eq!(d.info(false)["readonly"], false);
    }
    #[test]
    fn match_exact_model_and_vendor() {
        assert_eq!(provider("Acer", "Predator PT515-51"), Provider::Triton515);
        assert_eq!(provider("ACER", "pt515-51"), Provider::Triton515);
        for model in ["Predator PT515-510", "Predator PH315-54", "Nitro AN515-58", "Helios Neo 16"] {
            assert_eq!(provider("Acer", model), Provider::AcerProbe);
        }
        for vendor in ["ASUSTeK COMPUTER INC.", "Acer Other", "Lenovo", ""] {
            assert_eq!(provider(vendor, "Predator PT515-51"), Provider::Windows);
        }
        assert_eq!(provider("Acer", ""), Provider::Windows);
    }
}
