//! Manifesto da release (`latest.json` + `latest.json.minisig`).
//! O manifesto é assinado; ele diz qual zip baixar, o SHA-256 e o tamanho exatos.
//! O zip também tem a própria assinatura (`.minisig`), então são duas travas independentes.

use crate::assinatura::Chaves;
use crate::rede::{self, Politica};
use crate::{Erro, Res};
use serde::{Deserialize, Serialize};

/// Canais oficiais: duas releases "ponteiro" de tag fixa no mesmo repositório, cada uma só com o
/// `latest.json` (+ `.minisig`) do seu canal, apontando para os arquivos da release versionada
/// (`build-vX.Y.Z` ou `launcher-vX.Y.Z`). Ver RELEASES.md. O repositório ainda não existe.
pub const URL_PADRAO: &str =
    "https://github.com/vblank-lab/vblank/releases/download/canal-build/latest.json";
pub const URL_LAUNCHER: &str =
    "https://github.com/vblank-lab/vblank/releases/download/canal-launcher/latest.json";

/// Nome do arquivo opcional, ao lado do exe, que troca as fontes sem recompilar (servidor de teste
/// na rede local). Linhas `build=<url>` e `launcher=<url>`; uma URL sozinha vale como `build=`.
/// Linhas vazias e começadas por `#` são ignoradas.
pub const ARQUIVO_FONTE: &str = "vblank.lab.fonte.txt";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Fonte {
    pub build: Option<String>,
    pub launcher: Option<String>,
}

pub fn fonte_ao_lado(pasta: &std::path::Path) -> Option<Fonte> {
    let f = pasta.join(ARQUIVO_FONTE);
    let meta = std::fs::symlink_metadata(&f).ok()?;
    if !meta.is_file() || meta.len() > 4096 {
        return None;
    }
    let txt = std::fs::read_to_string(&f).ok()?;
    let mut fonte = Fonte::default();
    for l in txt.lines().map(|l| l.trim().trim_start_matches('\u{feff}').trim()) {
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        let (k, v) = match l.split_once('=') {
            Some((k, v)) if !k.contains('/') => (k.trim().to_ascii_lowercase(), v.trim()),
            _ => ("build".to_string(), l),
        };
        match k.as_str() {
            "build" if fonte.build.is_none() => fonte.build = Some(v.to_string()),
            "launcher" if fonte.launcher.is_none() => fonte.launcher = Some(v.to_string()),
            _ => {}
        }
    }
    (fonte != Fonte::default()).then_some(fonte)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Arquivo {
    pub versao: String,
    /// relativa ao manifesto ou absoluta (https)
    pub url: String,
    pub sha256: String,
    pub tamanho: u64,
    /// URL do .minisig; se faltar, usa `url + ".minisig"`
    #[serde(default)]
    pub assinatura: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Manifesto {
    pub esquema: u32,
    /// Número que só cresce. O launcher recusa manifesto com serial menor que o último visto
    /// (impede alguém de servir uma build velha e vulnerável assinada no passado).
    pub serial: u64,
    /// canal "build": o zip da build; canal "launcher": o exe novo. Um manifesto pode ter os dois.
    #[serde(default)]
    pub build: Option<Arquivo>,
    #[serde(default)]
    pub launcher: Option<Arquivo>,
    /// "o que mudou", por idioma (pt-BR, en, ...); texto curto
    #[serde(default)]
    pub notas: std::collections::BTreeMap<String, String>,
    /// Espaço livre que a build + cache precisam, em GB. Só informativo: o que a tela cobra está em `espaco.rs`.
    #[serde(default = "espaco_padrao")]
    pub espaco_gb: u64,
}

fn espaco_padrao() -> u64 {
    20
}

const LIMITE_ZIP: u64 = 8 * 1024 * 1024 * 1024; // 8 GB
const LIMITE_LAUNCHER: u64 = 64 * 1024 * 1024; // 64 MB

impl Manifesto {
    /// Lê e confere um manifesto a partir do texto e da assinatura.
    pub fn de_texto(texto: &str, minisig: &str, chaves: &Chaves) -> Res<Self> {
        chaves.verificar(texto.as_bytes(), minisig)?;
        let m: Manifesto = serde_json::from_str(texto)?;
        m.validar()?;
        Ok(m)
    }

    pub fn validar(&self) -> Res<()> {
        if self.esquema != 1 {
            return Err(Erro::novo("manifesto", format!("esquema {} desconhecido", self.esquema)));
        }
        if self.build.is_none() && self.launcher.is_none() {
            return Err(Erro::novo("manifesto", "manifesto vazio"));
        }
        for (k, v) in &self.notas {
            if k.len() > 8 || v.chars().count() > 1200 {
                return Err(Erro::novo("manifesto", "notas grandes demais"));
            }
        }
        if let Some(b) = &self.build {
            validar_arquivo(b, LIMITE_ZIP)?;
        }
        if let Some(l) = &self.launcher {
            validar_arquivo(l, LIMITE_LAUNCHER)?;
        }
        Ok(())
    }

    pub fn build_arq(&self) -> Res<&Arquivo> {
        self.build.as_ref().ok_or_else(|| Erro::novo("manifesto", "sem build no manifesto"))
    }

    /// Notas no idioma pedido, senão em inglês, senão em português.
    pub fn notas_em(&self, idioma: &str) -> Option<&str> {
        [idioma, "en", "pt-BR"].iter().find_map(|k| self.notas.get(*k)).map(String::as_str)
    }

    pub fn url_de(&self, base: &str, a: &Arquivo) -> (String, String) {
        let u = rede::resolver(base, &a.url);
        let s = match &a.assinatura {
            Some(s) => rede::resolver(base, s),
            None => format!("{u}.minisig"),
        };
        (u, s)
    }
}

fn validar_arquivo(a: &Arquivo, limite: u64) -> Res<()> {
    let hex_ok = a.sha256.len() == 64 && a.sha256.chars().all(|c| c.is_ascii_hexdigit());
    let versao_ok = !a.versao.is_empty()
        && a.versao.len() <= 32
        && a.versao.chars().all(|c| c.is_ascii_alphanumeric() || ".-_+".contains(c))
        && !a.versao.starts_with('.');
    if !hex_ok || !versao_ok || a.tamanho == 0 || a.tamanho > limite {
        return Err(Erro::novo("manifesto", format!("arquivo inválido: {a:?}")));
    }
    Ok(())
}

/// Baixa `url` e `url.minisig`, confere e devolve o manifesto.
pub fn buscar(url: &str, chaves: &Chaves, pol: Politica, serial_visto: u64) -> Res<Manifesto> {
    let texto = rede::baixar_texto(url, 64 * 1024, pol)?;
    let sig = rede::baixar_texto(&format!("{url}.minisig"), 4096, pol)?;
    let m = Manifesto::de_texto(&texto, &sig, chaves)?;
    if m.serial < serial_visto {
        return Err(Erro::novo(
            "manifesto_velho",
            format!("serial {} menor que o já visto {}", m.serial, serial_visto),
        ));
    }
    Ok(m)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn fonte_ao_lado_do_exe() {
        let d = std::env::temp_dir().join(format!("vblank-fonte-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        assert_eq!(fonte_ao_lado(&d), None);
        std::fs::write(d.join(ARQUIVO_FONTE), "\u{feff}# teste na LAN\r\n\r\n  http://192.168.1.10:8080/build/latest.json  \r\n").unwrap();
        let f = fonte_ao_lado(&d).unwrap();
        assert_eq!(f.build.as_deref(), Some("http://192.168.1.10:8080/build/latest.json"));
        assert_eq!(f.launcher, None);
        std::fs::write(d.join(ARQUIVO_FONTE), "build = http://192.168.1.10/b.json\nlauncher=http://192.168.1.10/l.json?x=1\nlixo=1\n").unwrap();
        let f = fonte_ao_lado(&d).unwrap();
        assert_eq!(f.build.as_deref(), Some("http://192.168.1.10/b.json"));
        assert_eq!(f.launcher.as_deref(), Some("http://192.168.1.10/l.json?x=1"));
        std::fs::write(d.join(ARQUIVO_FONTE), "# só comentário\n").unwrap();
        assert_eq!(fonte_ao_lado(&d), None);
        std::fs::write(d.join(ARQUIVO_FONTE), "x".repeat(5000)).unwrap();
        assert_eq!(fonte_ao_lado(&d), None);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
