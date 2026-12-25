//! Starting with Windows as a task of the current user. The `Run` key of the registry is a queue: Explorer starts
//! what is in it one after the other, and may wait 30 seconds for each. A task starts right at sign-in.
use windows::core::*;
use windows::Win32::Foundation::VARIANT_TRUE;
use windows::Win32::System::Com::*;
use windows::Win32::System::TaskScheduler::*;
use windows::Win32::System::Variant::VARIANT;

fn folder() -> Result<ITaskFolder> {
    let none = VARIANT::default();
    unsafe {
        // Does nothing on a thread that has COM already.
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let s: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
        s.Connect(&none, &none, &none, &none)?;
        s.GetFolder(&BSTR::from("\\"))
    }
}
fn var(k: &str) -> String {
    std::env::var(k).unwrap_or_default()
}
/// All users share one list of tasks, so each has a name of their own in it.
fn task(name: &str) -> BSTR {
    BSTR::from(format!("{name} ({})", var("USERNAME")))
}

pub fn on(name: &str) -> bool {
    unsafe { folder().and_then(|f| f.GetTask(&task(name))).and_then(|t| t.Enabled()).is_ok_and(|on| on.as_bool()) }
}
pub fn add(name: &str, exe: &str) -> Result<()> {
    let safe = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let user = safe(&format!("{}\\{}", var("USERDOMAIN"), var("USERNAME")));
    // Left to itself, a task waits for mains power, ends after three days and runs below normal priority.
    let xml = format!(
        r#"<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
<Triggers><LogonTrigger><UserId>{user}</UserId></LogonTrigger></Triggers>
<Principals><Principal id="Author"><UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
<Settings><MultipleInstancesPolicy>Parallel</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><ExecutionTimeLimit>PT0S</ExecutionTimeLimit><Priority>5</Priority></Settings>
<Actions Context="Author"><Exec><Command>{}</Command></Exec></Actions>
</Task>"#,
        safe(&format!("\"{exe}\""))
    );
    let none = VARIANT::default();
    unsafe {
        let t = folder()?.RegisterTask(&task(name), &BSTR::from(xml), TASK_CREATE_OR_UPDATE.0, &none, &none, TASK_LOGON_INTERACTIVE_TOKEN, &none)?;
        // Somebody may have switched it off in Windows before.
        t.SetEnabled(VARIANT_TRUE)
    }
}
pub fn remove(name: &str) -> Result<()> {
    unsafe {
        let f = folder()?;
        if f.GetTask(&task(name)).is_err() {
            return Ok(());
        }
        f.DeleteTask(&task(name), 0)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_task_comes_and_goes() {
        let name = format!("Marsa test {}", std::process::id());
        assert!(!super::on(&name));
        super::add(&name, r"C:\a & b\مرسى\marsa.exe").unwrap();
        let on = super::on(&name);
        super::remove(&name).unwrap();
        assert!(on && !super::on(&name));
        super::remove(&name).unwrap();
    }
}
