//! Acer `BatteryControl` is independent of the gaming and USB power methods.
//! Layout documented at <https://docs.kernel.org/wmi/devices/acer-wmi-battery.html>
use super::{
    connect_ns, get_prop, Error, IWbemClassObject, IWbemServices, Result, Target, Var, BSTR, HSTRING, VT_ARRAY,
    VT_BSTR, VT_UI1, WBEM_GENERIC_FLAG_TYPE,
};

pub(crate) struct Battery {
    svc: IWbemServices,
    target: Target,
}

fn invalid() -> Error {
    Error::NotPresent("Acer BatteryControl")
}

impl Battery {
    pub(crate) fn open() -> Result<Self> {
        let svc = connect_ns("ROOT\\WMI")?;
        let target = Target::find(&svc, "BatteryControl")?;
        let mut guid = Var::empty();
        unsafe {
            target.class.GetQualifierSet()?.Get(&HSTRING::from("guid"), 0, &raw mut guid.0, std::ptr::null_mut())?;
            if guid.vt() != VT_BSTR
                || !guid
                    .0
                    .Anonymous
                    .Anonymous
                    .Anonymous
                    .bstrVal
                    .to_string()
                    .eq_ignore_ascii_case("{79772EC5-04B1-4BFD-843C-61E7F77B6CC9}")
            {
                return Err(invalid());
            }
        }
        Ok(Self { svc, target })
    }

    fn call(&self, enable: Option<bool>) -> Result<IWbemClassObject> {
        let method = if enable.is_some() { "SetBatteryHealthControl" } else { "GetBatteryHealthControlStatus" };
        let mut signature = None;
        let mut output = None;
        unsafe {
            self.target.class.GetMethod(&HSTRING::from(method), 0, &raw mut signature, std::ptr::null_mut())?;
            let args = signature.ok_or_else(invalid)?.SpawnInstance(0)?;
            let put = |name: &str, value: &Var| args.Put(&HSTRING::from(name), 0, &raw const value.0, 0);
            let byte = |v| Var::with(VT_UI1, |u| u.bVal = v);
            put("uBatteryNo", &byte(1))?;
            if let Some(on) = enable {
                put("uFunctionMask", &byte(1))?;
                put("uFunctionStatus", &byte(u8::from(on)))?;
                put("uReservedIn", &Var::bytes(&[0; 5])?)?;
            } else {
                put("uFunctionQuery", &byte(1))?;
                put("uReserved", &Var::bytes(&[0; 2])?)?;
            }
            self.svc.ExecMethod(
                &self.target.path,
                &BSTR::from(method),
                WBEM_GENERIC_FLAG_TYPE(0),
                None,
                &args,
                Some(&raw mut output),
                None,
            )?;
        }
        output.ok_or_else(invalid)
    }

    pub(crate) fn read(&self) -> Result<(u8, [u8; 2], [u8; 5])> {
        let output = self.call(None)?;
        let bytes = |name| {
            let v = get_prop(&output, name)?;
            if v.vt().0 != VT_ARRAY.0 | VT_UI1.0 {
                return Err(invalid());
            }
            v.as_bytes().ok_or_else(invalid)
        };
        let mask = get_prop(&output, "uFunctionList")?;
        if mask.vt() != VT_UI1 {
            return Err(invalid());
        }
        Ok((
            u8::try_from(mask.as_u64().ok_or_else(invalid)?).map_err(|_| invalid())?,
            bytes("uReturn")?.try_into().map_err(|_| invalid())?,
            bytes("uFunctionStatus")?.try_into().map_err(|_| invalid())?,
        ))
    }

    pub(crate) fn set(&self, on: bool) -> Result<()> {
        let output = self.call(Some(on))?;
        if get_prop(&output, "uReturn")?.as_u64() == Some(0) {
            Ok(())
        } else {
            Err(invalid())
        }
    }
}
