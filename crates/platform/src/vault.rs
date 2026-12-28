//! Passwords, in the vault Windows has for them (the Credential Manager). Only this user of this PC can read them.
use windows::core::*;
use windows::Win32::Security::Credentials::*;

fn name(of: &str) -> HSTRING {
    HSTRING::from(format!("Marsa mail {of}"))
}
pub fn keep(of: &str, secret: &str) -> Result<()> {
    let (target, user) = (name(of), HSTRING::from(of));
    let mut b = secret.as_bytes().to_vec();
    let c = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(target.as_ptr() as _),
        UserName: PWSTR(user.as_ptr() as _),
        CredentialBlobSize: b.len() as u32,
        CredentialBlob: b.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    unsafe { CredWriteW(&c, 0) }
}
pub fn read(of: &str) -> Option<String> {
    unsafe {
        let mut c = std::ptr::null_mut::<CREDENTIALW>();
        CredReadW(&name(of), CRED_TYPE_GENERIC, None, &mut c).ok()?;
        let b = std::slice::from_raw_parts((*c).CredentialBlob, (*c).CredentialBlobSize as usize).to_vec();
        CredFree(c as _);
        String::from_utf8(b).ok()
    }
}
pub fn forget(of: &str) {
    unsafe {
        let _ = CredDeleteW(&name(of), CRED_TYPE_GENERIC, None);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn keeps_reads_and_forgets() {
        let of = format!("test-{}@example.com", std::process::id());
        assert_eq!(super::read(&of), None);
        super::keep(&of, "abcdefghijklmnop").unwrap();
        super::keep(&of, "bcdefghijklmnopq").unwrap();
        let is = super::read(&of);
        super::forget(&of);
        assert_eq!(is.as_deref(), Some("bcdefghijklmnopq"));
        assert_eq!(super::read(&of), None);
    }
}
