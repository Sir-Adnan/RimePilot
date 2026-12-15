//! Standard-user WMI reads and scoped writes for a single embedded panel.
use super::{
    connect_ns, get_prop, Error, IWbemClassObject, IWbemServices, Result, Var, BSTR, HSTRING, VT_BSTR, VT_UI1,
    WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY, WBEM_FLAG_RETURN_WBEM_COMPLETE, WBEM_GENERIC_FLAG_TYPE,
};

fn unavailable() -> Error {
    Error::NotPresent("single active laptop panel")
}

fn unique(svc: &IWbemServices, class: &str) -> Result<IWbemClassObject> {
    let mut objects = [None, None];
    let mut count = 0;
    unsafe {
        let en = svc.ExecQuery(
            &BSTR::from("WQL"),
            &BSTR::from(format!("SELECT * FROM {class} WHERE Active = TRUE")),
            WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
            None,
        )?;
        // WBEM_S_FALSE confirms enumeration ended. A timeout is ambiguous.
        let status = en.Next(900, &mut objects, &raw mut count);
        status.ok()?;
        if status.0 != 1 || count != 1 {
            return Err(unavailable());
        }
    }
    objects[0].take().ok_or_else(unavailable)
}

fn string(obj: &IWbemClassObject, key: &str) -> Result<BSTR> {
    let value = get_prop(obj, key)?;
    if value.vt() != VT_BSTR {
        return Err(unavailable());
    }
    Ok(unsafe { (*value.0.Anonymous.Anonymous.Anonymous.bstrVal).clone() })
}

/// A short-lived view. Re-open it before applying or restoring a change.
pub struct Panel {
    svc: IWbemServices,
    instance: BSTR,
}

impl Panel {
    /// # Errors
    /// Requires one active embedded display reported by the local WMI provider.
    pub fn open() -> Result<Self> {
        let svc = connect_ns("ROOT\\WMI")?;
        let connection = unique(&svc, "WmiMonitorConnectionParams")?;
        let output = get_prop(&connection, "VideoOutputTechnology")?.as_u64();
        if !matches!(output, Some(6 | 11 | 13 | 0x8000_0000)) {
            return Err(unavailable());
        }
        let instance = string(&connection, "InstanceName")?;
        if instance.is_empty() {
            return Err(unavailable());
        }
        Ok(Self { svc, instance })
    }

    #[must_use]
    pub fn identity(&self) -> String {
        self.instance.to_string()
    }

    fn same_panel(&self, class: &str) -> Result<IWbemClassObject> {
        let object = unique(&self.svc, class)?;
        if string(&object, "InstanceName")? != self.instance {
            return Err(unavailable());
        }
        Ok(object)
    }

    /// # Errors
    /// Missing, inconsistent or out-of-range levels cannot be used for restoration.
    pub fn brightness(&self) -> Result<(u8, Vec<u8>)> {
        let object = self.same_panel("WmiMonitorBrightness")?;
        let current = get_prop(&object, "CurrentBrightness")?.as_u64().and_then(|v| u8::try_from(v).ok());
        let current = current.ok_or_else(unavailable)?;
        let levels = get_prop(&object, "Level")?.as_bytes().ok_or_else(unavailable)?;
        if !levels.contains(&current) || levels.iter().any(|&n| n > 100) || levels.len() > 101 {
            return Err(unavailable());
        }
        Ok((current, levels))
    }

    /// # Errors
    /// Refuses a stale current value, unknown target or unconfirmed firmware response.
    pub fn change(&self, expected: u8, target: u8) -> Result<()> {
        let (current, levels) = self.brightness()?;
        if current != expected || !levels.contains(&target) {
            return Err(unavailable());
        }
        let methods = self.same_panel("WmiMonitorBrightnessMethods")?;
        let path = string(&methods, "__RELPATH")?;
        let (mut class, mut sig, mut out) = (None, None, None);
        unsafe {
            self.svc.GetObject(
                &BSTR::from("WmiMonitorBrightnessMethods"),
                WBEM_FLAG_RETURN_WBEM_COMPLETE,
                None,
                Some(&raw mut class),
                None,
            )?;
            class.ok_or_else(unavailable)?.GetMethod(
                &HSTRING::from("WmiSetBrightness"),
                0,
                &raw mut sig,
                std::ptr::null_mut(),
            )?;
            let args = sig.ok_or_else(unavailable)?.SpawnInstance(0)?;
            let timeout = Var::i4(0);
            let level = Var::with(VT_UI1, |u| u.bVal = target);
            args.Put(&HSTRING::from("Timeout"), 0, &raw const timeout.0, 0)?;
            args.Put(&HSTRING::from("Brightness"), 0, &raw const level.0, 0)?;
            self.svc.ExecMethod(
                &path,
                &BSTR::from("WmiSetBrightness"),
                WBEM_GENERIC_FLAG_TYPE(0),
                None,
                &args,
                Some(&raw mut out),
                None,
            )?;
        }
        if get_prop(&out.ok_or_else(unavailable)?, "ReturnValue")?.as_u64() != Some(0) {
            return Err(unavailable());
        }
        Ok(())
    }
}
