//! Autoatualização do launcher, com o mesmo esquema da build:
//! manifesto assinado → tamanho + SHA-256 → assinatura do exe → troca atômica.
//! O exe em uso não pode ser apagado no Windows, mas pode ser renomeado: o atual vira `.old`
//! e o novo assume o nome. O `.old` é apagado na próxima abertura.

use crate::assinatura::Chaves;
use crate::hash::{iguais, sha256_arquivo};
use crate::manifesto::Manifesto;
use crate::rede::{self, Politica};
use crate::{insistir, Erro, Res};
use std::path::{Path, PathBuf};

/// "0.1.10" > "0.1.9". Partes não numéricas contam como 0.
pub fn mais_nova(candidata: &str, atual: &str) -> bool {
    let p = |s: &str| -> Vec<u64> { s.split(['.', '-', '+']).map(|x| x.parse().unwrap_or(0)).collect() };
    let (a, b) = (p(candidata), p(atual));
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (a.get(i).copied().unwrap_or(0), b.get(i).copied().unwrap_or(0));
        if x != y {
            return x > y;
        }
    }
    false
}

/// Há launcher novo no manifesto?
pub fn disponivel<'a>(m: &'a Manifesto, atual: &str) -> Option<&'a crate::manifesto::Arquivo> {
    m.launcher.as_ref().filter(|l| mais_nova(&l.versao, atual))
}

/// O exe em uso já é exatamente o do manifesto? Evita um laço de "atualiza e reabre" se a versão
/// escrita no manifesto não bater com a de dentro do exe.
pub fn ja_instalado(m: &Manifesto, exe_atual: &Path) -> bool {
    m.launcher.as_ref().is_some_and(|l| sha256_arquivo(exe_atual).is_ok_and(|s| iguais(&s, &l.sha256)))
}

/// Baixa e confere o exe novo para `<exe>.new`. Não troca nada ainda.
/// O download vai para `<exe>.parte` (retomável); só vira `.new` depois de conferido.
pub fn baixar(
    m: &Manifesto,
    url_manifesto: &str,
    exe_atual: &Path,
    chaves: &Chaves,
    pol: Politica,
    progresso: impl FnMut(u64, u64) -> bool,
) -> Res<PathBuf> {
    let l = m.launcher.as_ref().ok_or_else(|| Erro::novo("atualizar", "sem launcher no manifesto"))?;
    let (url, url_sig) = m.url_de(url_manifesto, l);
    let parte = exe_atual.with_extension(format!("exe.{}.parte", &l.sha256[..12]));
    let novo = exe_atual.with_extension("exe.new");
    let _ = std::fs::remove_file(&novo);
    limpar_partes(exe_atual, Some(&parte));
    if let Err(e) = rede::baixar_arquivo(&url, &parte, l.tamanho, pol, progresso) {
        if !matches!(e.codigo, "rede" | "cancelado") {
            let _ = std::fs::remove_file(&parte);
        }
        return Err(e);
    }
    let r = (|| {
        if !iguais(&sha256_arquivo(&parte)?, &l.sha256) {
            return Err(Erro::novo("sha256", "launcher novo com SHA-256 diferente"));
        }
        let sig = rede::baixar_texto(&url_sig, 4096, pol)?;
        chaves.verificar_arquivo(&parte, &sig)?;
        insistir(|| std::fs::rename(&parte, &novo))?;
        Ok(novo.clone())
    })();
    if r.is_err() {
        let _ = std::fs::remove_file(&parte);
        let _ = std::fs::remove_file(&novo);
    }
    r
}

/// Troca o exe: atual → `.old`, novo → nome do atual. Se a segunda etapa falhar, desfaz.
pub fn trocar(exe_atual: &Path, novo: &Path) -> Res<()> {
    let velho = exe_atual.with_extension("exe.old");
    let _ = std::fs::remove_file(&velho);
    insistir(|| std::fs::rename(exe_atual, &velho))?;
    if let Err(e) = insistir(|| std::fs::rename(novo, exe_atual)) {
        let _ = insistir(|| std::fs::rename(&velho, exe_atual));
        return Err(e.into());
    }
    Ok(())
}

/// Apaga pedaços de launcher baixados pela metade ao lado do exe (a pessoa vê esses arquivos na
/// área de trabalho); `manter` fica para ser retomado.
fn limpar_partes(exe_atual: &Path, manter: Option<&Path>) {
    let (Some(dir), Some(nome)) = (exe_atual.parent(), exe_atual.file_name()) else { return };
    let prefixo = format!("{}.", nome.to_string_lossy());
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().to_string();
        // só o nosso formato: <exe>.<12 hex>.parte
        let nosso = n.strip_prefix(&prefixo).and_then(|r| r.strip_suffix(".parte")).is_some_and(|h| h.len() == 12 && h.bytes().all(|b| b.is_ascii_hexdigit()));
        if nosso && manter != Some(e.path().as_path()) {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// Chamado ao abrir: apaga o `.old` de uma troca anterior e um `.new` que sobrou.
pub fn limpar_velho(exe_atual: &Path) {
    let _ = std::fs::remove_file(exe_atual.with_extension("exe.old"));
    let _ = std::fs::remove_file(exe_atual.with_extension("exe.new"));
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn compara_versoes() {
        assert!(mais_nova("0.1.1", "0.1.0"));
        assert!(mais_nova("0.1.10", "0.1.9"));
        assert!(mais_nova("1.0", "0.9.9"));
        assert!(!mais_nova("0.1.0", "0.1.0"));
        assert!(!mais_nova("0.0.9", "0.1.0"));
    }

    #[test]
    fn mesmo_exe_nao_atualiza_de_novo() {
        let f = std::env::temp_dir().join(format!("vbl-mesmo-{}.exe", std::process::id()));
        std::fs::write(&f, b"v2").unwrap();
        let m = |sha: String| Manifesto {
            esquema: 1,
            serial: 1,
            build: None,
            launcher: Some(crate::manifesto::Arquivo { versao: "9.9.9".into(), url: "x".into(), sha256: sha, tamanho: 2, assinatura: None }),
            notas: Default::default(),
            espaco_gb: 1,
        };
        assert!(ja_instalado(&m(crate::hash::sha256_bytes(b"v2")), &f));
        assert!(!ja_instalado(&m(crate::hash::sha256_bytes(b"v3")), &f));
        std::fs::remove_file(&f).unwrap();
    }

    #[test]
    fn troca_exe_e_limpa() {
        let t = std::env::temp_dir().join(format!("vbl-troca-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        std::fs::create_dir_all(&t).unwrap();
        let atual = t.join("vblank.lab.exe");
        let novo = t.join("vblank.lab.exe.new");
        std::fs::write(&atual, b"v1").unwrap();
        std::fs::write(&novo, b"v2").unwrap();
        trocar(&atual, &novo).unwrap();
        assert_eq!(std::fs::read(&atual).unwrap(), b"v2");
        assert_eq!(std::fs::read(t.join("vblank.lab.exe.old")).unwrap(), b"v1");
        limpar_velho(&atual);
        assert!(!t.join("vblank.lab.exe.old").exists());
        // pedaços de outras versões somem; o atual e os arquivos da pessoa ficam
        for n in ["vblank.lab.exe.aaaaaaaaaaaa.parte", "vblank.lab.exe.bbbbbbbbbbbb.parte", "vblank.lab.exe.foto.parte", "outro.parte"] {
            std::fs::write(t.join(n), b"x").unwrap();
        }
        limpar_partes(&atual, Some(&t.join("vblank.lab.exe.bbbbbbbbbbbb.parte")));
        let tem = |n: &str| t.join(n).exists();
        assert!(!tem("vblank.lab.exe.aaaaaaaaaaaa.parte") && tem("vblank.lab.exe.bbbbbbbbbbbb.parte") && tem("vblank.lab.exe.foto.parte") && tem("outro.parte"));
        std::fs::remove_dir_all(&t).unwrap();
    }
}
