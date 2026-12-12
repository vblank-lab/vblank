//! Validação de caminhos vindos de fora (zip, files.json, manifesto).
//! Um caminho só é aceito se for relativo, sem `..`, sem letra de unidade, sem fluxo alternativo
//! (`:`), sem nomes reservados do Windows e sem caracteres proibidos.

use crate::{Erro, Res};
use std::path::{Component, Path, PathBuf};

const RESERVADOS: [&str; 22] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// Converte um nome de entrada ("bin/larp.exe") em caminho relativo seguro.
/// Uma barra final (entrada de pasta no zip) é aceita e removida.
pub fn relativo_seguro(nome: &str) -> Res<PathBuf> {
    let ruim = |m: &str| Erro::novo("caminho_invalido", format!("{m}: {nome:?}"));
    if nome.is_empty() || nome.len() > 240 {
        return Err(ruim("tamanho"));
    }
    let n = nome.replace('\\', "/");
    let n = n.strip_suffix('/').unwrap_or(&n);
    if n.is_empty() || n.starts_with('/') {
        return Err(ruim("absoluto"));
    }
    let mut saida = PathBuf::new();
    for parte in n.split('/') {
        if parte.is_empty() || parte == "." || parte == ".." {
            return Err(ruim("componente"));
        }
        if parte.chars().any(|c| (c as u32) < 0x20 || "<>:\"|?*".contains(c)) {
            return Err(ruim("caractere"));
        }
        if parte.ends_with('.') || parte.ends_with(' ') || parte.starts_with(' ') {
            return Err(ruim("final"));
        }
        let base = parte.split('.').next().unwrap_or("").to_ascii_lowercase();
        if RESERVADOS.contains(&base.as_str()) {
            return Err(ruim("reservado"));
        }
        saida.push(parte);
    }
    // Defesa em profundidade: o resultado só pode ter componentes normais.
    if !saida.components().all(|c| matches!(c, Component::Normal(_))) {
        return Err(ruim("componente"));
    }
    Ok(saida)
}

/// `alvo` (já existente) está dentro de `raiz`, depois de resolver links?
pub fn dentro_de(raiz: &Path, alvo: &Path) -> bool {
    match (dunce(raiz), dunce(alvo)) {
        (Some(r), Some(a)) => a.starts_with(&r),
        _ => false,
    }
}

/// canonicalize sem falhar feio; mantém o prefixo `\\?\` dos dois lados, então a comparação é justa.
fn dunce(p: &Path) -> Option<PathBuf> {
    std::fs::canonicalize(p).ok()
}

/// A entrada é um link simbólico, junção ou outro ponto de nova análise?
pub fn e_link(meta: &std::fs::Metadata) -> bool {
    if meta.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn aceita_normais() {
        assert_eq!(relativo_seguro("bin/larp.exe").unwrap(), PathBuf::from("bin").join("larp.exe"));
        assert_eq!(relativo_seguro("bin\\fsr\\a.dll").unwrap(), PathBuf::from("bin/fsr/a.dll"));
        assert_eq!(relativo_seguro("pasta/").unwrap(), PathBuf::from("pasta"));
        assert!(relativo_seguro("perfis.json").is_ok());
    }

    #[test]
    fn recusa_fuga_e_absolutos() {
        for ruim in [
            "../x", "a/../../x", "/etc/x", "\\x", "C:/Windows/x", "C:x", "a/./b", "a//b", "",
            "a/b:ads", "nul", "bin/CON.txt", "a/b.", "a /b", " a", "x\u{1}y", "a/*", "..",
        ] {
            assert!(relativo_seguro(ruim).is_err(), "deveria recusar {ruim:?}");
        }
    }
}
