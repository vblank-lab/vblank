//! Baixar, conferir e instalar a build; e reconferir antes de cada JOGAR.
//!
//! Camadas: manifesto assinado → SHA-256 + tamanho do zip → assinatura do zip → extração segura →
//! `files.json` assinado (lista de todo arquivo da build com SHA-256) → reconferência antes de jogar.

use crate::assinatura::Chaves;
use crate::caminho::{e_link, relativo_seguro};
use crate::extrair::{extrair, Limites};
use crate::hash::{iguais, sha256_arquivo};
use crate::manifesto::Manifesto;
use crate::rede::{self, Politica};
use crate::{insistir, Erro, Res};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const LISTA: &str = "files.json";
pub const LISTA_SIG: &str = "files.json.minisig";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListaArquivos {
    pub versao: String,
    /// caminho relativo com "/" → sha256
    pub arquivos: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct InfoBuild {
    pub versao: String,
    pub pasta: PathBuf,
}

/// Extensões que nunca podem aparecer na build sem estar na lista assinada.
const EXECUTAVEIS: [&str; 12] =
    ["exe", "dll", "sys", "bat", "cmd", "ps1", "vbs", "js", "msi", "com", "scr", "lnk"];

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Fase {
    Baixando,
    Conferindo,
    Extraindo,
    Pronto,
}

/// Instala a build descrita no manifesto em `builds/<versao>` e marca como atual.
pub fn instalar(
    m: &Manifesto,
    url_manifesto: &str,
    builds: &Path,
    chaves: &Chaves,
    pol: Politica,
    mut progresso: impl FnMut(Fase, u64, u64) -> bool,
) -> Res<InfoBuild> {
    std::fs::create_dir_all(builds)?;
    let arq = m.build_arq()?;
    let ver = &arq.versao;
    let final_ = builds.join(ver);
    if let Ok(info) = conferir_build(&final_, chaves) {
        marcar_atual(builds, ver)?;
        return Ok(info);
    }
    let (url, url_sig) = m.url_de(url_manifesto, arq);
    // o nome leva o SHA: um download parcial só é retomado se for do mesmo arquivo
    let zip = builds.join(format!(".baixando-{ver}-{}.zip", &arq.sha256[..12]));
    let tmp = builds.join(format!(".extraindo-{ver}"));
    let _ = std::fs::remove_dir_all(&tmp);
    limpar_parciais(builds, &zip);
    let ja = std::fs::metadata(&zip).map(|m| m.len()).unwrap_or(0);
    if let Some(livre) = crate::pastas::espaco_livre(builds) {
        cabe(arq.tamanho, ja, livre)?;
    }

    let r = (|| {
        rede::baixar_arquivo(&url, &zip, arq.tamanho, pol, |a, t| progresso(Fase::Baixando, a, t))?;
        progresso(Fase::Conferindo, 0, 1);
        let sha = sha256_arquivo(&zip)?;
        if !iguais(&sha, &arq.sha256) {
            return Err(Erro::novo("sha256", format!("esperado {} veio {sha}", arq.sha256)));
        }
        let sig = rede::baixar_texto(&url_sig, 4096, pol)?;
        chaves.verificar_arquivo(&zip, &sig)?;
        progresso(Fase::Extraindo, 0, 1);
        extrair(&zip, &tmp, Limites::default())?;
        let info = conferir_build(&tmp, chaves)?;
        if info.versao != *ver {
            return Err(Erro::novo("build", "versão do files.json difere do manifesto"));
        }
        // o antivírus costuma segurar os arquivos recém-extraídos por alguns segundos
        if final_.exists() {
            insistir(|| std::fs::remove_dir_all(&final_))?;
        }
        insistir(|| std::fs::rename(&tmp, &final_))?;
        marcar_atual(builds, ver)?;
        limpar_antigas(builds, ver);
        progresso(Fase::Pronto, 1, 1);
        conferir_build(&final_, chaves)
    })();
    // o que caiu por fora (rede, relógio, antivírus) não estraga o que já foi baixado: continua de onde
    // parou. Arquivo errado ou disco cheio: apaga.
    let manter = matches!(&r, Err(e) if matches!(e.codigo, "rede" | "cancelado" | "relogio" | "sem_build" | "arquivo_preso" | "sem_permissao"));
    if !manter {
        let _ = std::fs::remove_file(&zip);
    }
    let _ = std::fs::remove_dir_all(&tmp);
    r
}

/// Há espaço para o que falta do zip mais a build aberta (2x o zip) e uma folga?
/// Melhor avisar antes do que encher o disco e parar no meio.
fn cabe(zip: u64, ja: u64, livre: u64) -> Res<()> {
    let precisa = zip.saturating_sub(ja) + zip.saturating_mul(2) + 64 * 1024 * 1024;
    if livre < precisa {
        return Err(Erro::novo("disco_cheio", format!("livre {} MB, precisa de {} MB", livre >> 20, precisa >> 20)));
    }
    Ok(())
}

/// Apaga downloads parciais de outras versões (o atual fica para ser retomado).
fn limpar_parciais(builds: &Path, manter: &Path) {
    if let Ok(rd) = std::fs::read_dir(builds) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if n.starts_with(".baixando-") && e.path() != manter {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

fn marcar_atual(builds: &Path, ver: &str) -> Res<()> {
    // arquivo novo + renomear: se faltar disco ou luz, o atual.txt antigo continua inteiro
    let tmp = builds.join("atual.txt.tmp");
    std::fs::write(&tmp, ver)?;
    insistir(|| std::fs::rename(&tmp, builds.join("atual.txt")))?;
    Ok(())
}

/// Deixa só a atual (e nada de pastas temporárias de tentativas antigas).
fn limpar_antigas(builds: &Path, atual: &str) {
    if let Ok(rd) = std::fs::read_dir(builds) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            let meta = match std::fs::symlink_metadata(e.path()) {
                Ok(m) => m,
                Err(_) => continue,
            };
            if meta.is_dir() && !e_link(&meta) && n != atual {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
    }
}

/// Pasta da build atual, se houver uma marcada.
pub fn pasta_atual(builds: &Path) -> Option<PathBuf> {
    let v = std::fs::read_to_string(builds.join("atual.txt")).ok()?;
    let v = v.trim();
    relativo_seguro(v).ok().filter(|p| p.components().count() == 1)?;
    Some(builds.join(v))
}

/// Confere a build instalada: assinatura do files.json e SHA-256 de cada arquivo;
/// nenhum executável fora da lista; nenhum link.
pub fn conferir_build(pasta: &Path, chaves: &Chaves) -> Res<InfoBuild> {
    let txt = std::fs::read_to_string(pasta.join(LISTA))
        .map_err(|_| Erro::novo("build_ausente", "sem files.json"))?;
    let sig = std::fs::read_to_string(pasta.join(LISTA_SIG))
        .map_err(|_| Erro::novo("assinatura", "sem files.json.minisig"))?;
    chaves.verificar(txt.as_bytes(), &sig)?;
    let lista: ListaArquivos = serde_json::from_str(&txt)?;
    let mut esperados = std::collections::HashSet::new();
    for (rel, sha) in &lista.arquivos {
        let p = pasta.join(relativo_seguro(rel)?);
        let meta = std::fs::symlink_metadata(&p)
            .map_err(|_| Erro::novo("build_corrompida", format!("falta {rel}")))?;
        if e_link(&meta) || !meta.is_file() {
            return Err(Erro::novo("build_corrompida", format!("não é arquivo: {rel}")));
        }
        if !iguais(&sha256_arquivo(&p)?, sha) {
            return Err(Erro::novo("build_corrompida", format!("alterado: {rel}")));
        }
        esperados.insert(rel.to_lowercase());
    }
    varrer_extras(pasta, pasta, &esperados)?;
    Ok(InfoBuild { versao: lista.versao, pasta: pasta.to_path_buf() })
}

fn varrer_extras(raiz: &Path, dir: &Path, ok: &std::collections::HashSet<String>) -> Res<()> {
    for e in std::fs::read_dir(dir)? {
        let e = e?;
        let p = e.path();
        let meta = std::fs::symlink_metadata(&p)?;
        if e_link(&meta) {
            return Err(Erro::novo("build_corrompida", format!("link na build: {}", p.display())));
        }
        if meta.is_dir() {
            varrer_extras(raiz, &p, ok)?;
            continue;
        }
        let rel = p.strip_prefix(raiz).unwrap_or(&p).to_string_lossy().replace('\\', "/");
        let lower = rel.to_lowercase();
        if lower == LISTA || lower == LISTA_SIG || ok.contains(&lower) {
            continue;
        }
        let ext = p.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
        if EXECUTAVEIS.contains(&ext.as_str()) {
            return Err(Erro::novo("build_corrompida", format!("executável fora da lista: {rel}")));
        }
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn avisa_disco_cheio_antes_de_baixar() {
        const MB: u64 = 1024 * 1024;
        assert!(cabe(100 * MB, 0, 400 * MB).is_ok());
        assert_eq!(cabe(100 * MB, 0, 300 * MB).unwrap_err().codigo, "disco_cheio");
        assert!(cabe(100 * MB, 90 * MB, 300 * MB).is_ok(), "o que já baixou não conta de novo");
        assert!(cabe(u64::MAX / 4, 0, 1).is_err());
    }
}
