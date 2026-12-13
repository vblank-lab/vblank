//! Pasta do vblank.lab (padrão `C:\vblank.lab`) e subpastas.

use crate::{Erro, Res};
use std::path::{Path, PathBuf};

pub const SUBPASTAS: [&str; 5] = ["dump", "builds", "cache", "logs", "saves"];

pub fn raiz_padrao() -> PathBuf {
    if cfg!(windows) {
        PathBuf::from("C:\\vblank.lab")
    } else {
        std::env::temp_dir().join("vblank.lab")
    }
}

/// Recusa lugares perigosos ou ruins para a pasta (sistema, raiz de unidade, rede, relativo).
pub fn raiz_ok(p: &Path) -> Res<()> {
    let s = p.to_string_lossy().replace('/', "\\");
    let l = s.trim_end_matches('\\').to_lowercase();
    let ruim = |m: &str| Err(Erro::novo("pasta_invalida", format!("{m}: {s}")));
    if !p.is_absolute() {
        return ruim("relativa");
    }
    if l.starts_with("\\\\") {
        return ruim("rede");
    }
    if l.len() <= 2 {
        return ruim("raiz da unidade");
    }
    let sistema = ["\\windows", "\\program files", "\\program files (x86)", "\\programdata", "\\$recycle.bin", "\\system volume information"];
    let resto = &l[2..];
    if sistema.iter().any(|x| resto == *x || resto.starts_with(&format!("{x}\\"))) {
        return ruim("pasta do sistema");
    }
    if s.chars().any(|c| "<>\"|?*".contains(c) || (c as u32) < 0x20) || s[2..].contains(':') {
        return ruim("caractere");
    }
    Ok(())
}

/// Cria a pasta e as subpastas. Não precisa de admin (usuários comuns podem criar pastas em C:\).
pub fn criar(raiz: &Path) -> Res<()> {
    raiz_ok(raiz)?;
    for s in SUBPASTAS {
        std::fs::create_dir_all(raiz.join(s)).map_err(|e| Erro::novo("pasta_sem_permissao", e.to_string()))?;
    }
    if !gravavel(raiz) {
        return Err(Erro::novo("pasta_sem_permissao", "a pasta existe, mas não deixa gravar"));
    }
    Ok(())
}

/// Dá para gravar onde o launcher grava? (a pasta pode existir e ser só de leitura)
pub fn gravavel(raiz: &Path) -> bool {
    ["builds", "cache", "logs", "saves"].iter().all(|s| {
        let f = raiz.join(s).join(format!(".teste-{}", std::process::id()));
        let r = std::fs::write(&f, b"");
        let _ = std::fs::remove_file(&f);
        // disco cheio ou arquivo em uso têm aviso próprio: aqui só interessa permissão
        !matches!(r, Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied || e.raw_os_error() == Some(19))
    })
}

/// Quem apaga "cache" ou "logs" à mão para limpar não está começando do zero: se a pasta já era nossa (duas ou mais
/// das subpastas estão lá), as que faltam voltam sozinhas. Pasta nova continua passando pela pergunta.
pub fn refazer(raiz: &Path) {
    let faltam: Vec<_> = SUBPASTAS.iter().filter(|s| !raiz.join(s).is_dir()).collect();
    if !faltam.is_empty() && SUBPASTAS.len() - faltam.len() >= 2 {
        for s in faltam {
            let _ = std::fs::create_dir(raiz.join(s));
        }
    }
}

pub fn criada(raiz: &Path) -> bool {
    SUBPASTAS.iter().all(|s| raiz.join(s).is_dir())
}

/// Espaço livre (bytes) na unidade de `p` (sobe até achar uma pasta que exista).
pub fn espaco_livre(p: &Path) -> Option<u64> {
    let mut q = p.to_path_buf();
    while !q.exists() {
        q = q.parent()?.to_path_buf();
    }
    livre_so(&q)
}

/// O disco de `p`, como a pessoa conhece ("C:"); sobe até achar uma pasta que exista.
#[cfg(windows)]
pub fn disco_de(p: &Path) -> Option<String> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::GetVolumePathNameW;
    let p = p.ancestors().find(|q| q.exists())?;
    let w: Vec<u16> = p.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut b = [0u16; 260];
    unsafe { GetVolumePathNameW(PCWSTR(w.as_ptr()), &mut b).ok()? };
    let fim = b.iter().position(|&c| c == 0)?;
    Some(String::from_utf16_lossy(&b[..fim]).trim_end_matches('\\').to_string())
}

#[cfg(not(windows))]
pub fn disco_de(_: &Path) -> Option<String> {
    None
}

#[cfg(windows)]
fn livre_so(p: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let w: Vec<u16> = p.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut livre = 0u64;
    unsafe { GetDiskFreeSpaceExW(PCWSTR(w.as_ptr()), Some(&mut livre), None, None).ok()? };
    Some(livre)
}

#[cfg(not(windows))]
fn livre_so(_: &Path) -> Option<u64> {
    None
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn valida_raiz() {
        assert!(raiz_ok(Path::new("C:\\vblank.lab")).is_ok());
        assert!(raiz_ok(Path::new("D:\\Jogos\\vblank.lab")).is_ok());
        for ruim in ["C:\\", "C:\\Windows\\x", "C:\\Program Files\\vblank", "\\\\srv\\x", "rel\\x", "C:\\a:b"] {
            assert!(raiz_ok(Path::new(ruim)).is_err(), "{ruim}");
        }
    }
    #[test]
    fn cria_subpastas() {
        let t = std::env::temp_dir().join(format!("vbl-pastas-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        assert!(!criada(&t));
        criar(&t).unwrap();
        assert!(criada(&t));
        assert!(espaco_livre(&t).unwrap_or(1) > 0);
        // apagou "cache" e "logs" à mão: voltam sozinhas
        std::fs::remove_dir(t.join("cache")).unwrap();
        std::fs::remove_dir(t.join("logs")).unwrap();
        assert!(!criada(&t));
        refazer(&t);
        assert!(criada(&t));
        // só uma sobrou: não é mais a nossa pasta, pergunta de novo
        for s in &SUBPASTAS[1..] {
            std::fs::remove_dir(t.join(s)).unwrap();
        }
        refazer(&t);
        assert!(!criada(&t) && !t.join("builds").exists());
        std::fs::remove_dir_all(&t).unwrap();
    }
}
