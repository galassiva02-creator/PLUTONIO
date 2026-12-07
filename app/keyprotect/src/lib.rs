//! Protezione di un segreto piccolo (la chiave privata di firma) legata all'utente di Windows.
//!
//! Windows: `CryptProtectData` / `CryptUnprotectData` (protezione dati dell'utente, DPAPI), senza interfaccia
//! (`CRYPTPROTECT_UI_FORBIDDEN`). Documentazione: https://learn.microsoft.com/windows/win32/api/dpapi/nf-dpapi-cryptprotectdata
//! Su Linux e macOS (solo prove e sviluppo: la prima versione è solo per Windows, D-02) il segreto NON è protetto:
//! il contenitore lo dichiara con un'intestazione diversa e `is_protected` restituisce falso.

const WINDOWS_TAG: &[u8] = b"PLUTONIO-DPAPI-1\n";
const PLAIN_TAG: &[u8] = b"PLUTONIO-PLAIN-1\n";

/// Vero se su questo sistema il segreto è protetto davvero.
pub fn is_protected() -> bool {
    cfg!(windows)
}

/// Restituisce il contenitore da scrivere su disco.
pub fn protect(secret: &[u8]) -> Result<Vec<u8>, String> {
    #[cfg(windows)]
    {
        let mut out = WINDOWS_TAG.to_vec();
        out.extend(win::protect(secret)?);
        Ok(out)
    }
    #[cfg(not(windows))]
    {
        let mut out = PLAIN_TAG.to_vec();
        out.extend_from_slice(secret);
        Ok(out)
    }
}

/// Rilegge il segreto dal contenitore.
pub fn unprotect(container: &[u8]) -> Result<Vec<u8>, String> {
    if let Some(rest) = container.strip_prefix(WINDOWS_TAG) {
        #[cfg(windows)]
        {
            return win::unprotect(rest);
        }
        #[cfg(not(windows))]
        {
            let _ = rest;
            return Err("chiave protetta da Windows: leggibile solo su quel PC".into());
        }
    }
    if let Some(rest) = container.strip_prefix(PLAIN_TAG) {
        if cfg!(windows) {
            return Err("contenitore non protetto rifiutato su Windows".into());
        }
        return Ok(rest.to_vec());
    }
    Err("contenitore della chiave non riconosciuto".into())
}

#[cfg(windows)]
mod win {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB};

    fn take(blob: &CRYPT_INTEGER_BLOB) -> Vec<u8> {
        let v = unsafe { std::slice::from_raw_parts(blob.pbData, blob.cbData as usize) }.to_vec();
        unsafe { LocalFree(blob.pbData as _) };
        v
    }

    pub fn protect(secret: &[u8]) -> Result<Vec<u8>, String> {
        let input = CRYPT_INTEGER_BLOB { cbData: secret.len() as u32, pbData: secret.as_ptr() as *mut u8 };
        let mut output = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
        let ok = unsafe { CryptProtectData(&input, std::ptr::null(), std::ptr::null(), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut output) };
        if ok == 0 {
            return Err(format!("CryptProtectData: errore {}", std::io::Error::last_os_error()));
        }
        Ok(take(&output))
    }

    pub fn unprotect(data: &[u8]) -> Result<Vec<u8>, String> {
        let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
        let mut output = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
        let ok = unsafe { CryptUnprotectData(&input, std::ptr::null_mut(), std::ptr::null(), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut output) };
        if ok == 0 {
            return Err(format!("CryptUnprotectData: errore {}", std::io::Error::last_os_error()));
        }
        Ok(take(&output))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn round_trip() {
        let c = super::protect(b"segreto di prova").unwrap();
        assert_eq!(super::unprotect(&c).unwrap(), b"segreto di prova");
        assert!(super::unprotect(b"altro").is_err());
    }
}
