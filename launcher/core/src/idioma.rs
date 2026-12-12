//! Idiomas: a lista (com o nome de cada um na própria língua) vem de `ui/idiomas.json`, a mesma que a tela usa.
//! Detecta o do Windows e cai num dos suportados.

use serde::Deserialize;
use std::sync::OnceLock;

#[derive(Debug, Deserialize)]
pub struct Entrada {
    pub codigo: String,
    /// o nome na própria língua ("Deutsch"), que é o que aparece na lista
    pub nome: String,
    /// árabe, hebraico, persa: a tela se espelha
    #[serde(default)]
    pub rtl: bool,
    /// locales do Windows (minúsculos) que escolhem este idioma
    pub windows: Vec<String>,
    /// o aviso de "falta o WebView2", que precisa aparecer sem a interface (gerado por tools/gerar-idiomas.mjs)
    #[serde(default)]
    pub webview: String,
}

pub fn todos() -> &'static [Entrada] {
    static T: OnceLock<Vec<Entrada>> = OnceLock::new();
    T.get_or_init(|| serde_json::from_str(include_str!("../../ui/idiomas.json")).expect("ui/idiomas.json"))
}

pub fn suportados() -> Vec<&'static str> {
    todos().iter().map(|e| e.codigo.as_str()).collect()
}

pub fn existe(codigo: &str) -> bool {
    todos().iter().any(|e| e.codigo == codigo)
}

/// O aviso de "falta o WebView2" no idioma (em inglês se faltar).
pub fn webview(idioma: &str) -> String {
    let ler = |c: &str| todos().iter().find(|e| e.codigo == c).map(|e| e.webview.clone()).filter(|t| !t.is_empty());
    ler(idioma).or_else(|| ler("en")).unwrap_or_default()
}

/// "pt-PT" → "pt-PT", "es-MX" → "es-419", "zh-Hant-TW" → "zh-TW", "nb-NO" → "no", "xx" → "en".
/// Tenta o locale inteiro e vai tirando pedaços do fim: "zh-hans-cn", "zh-hans", "zh".
pub fn escolher(locale: &str) -> &'static str {
    let l = locale.trim().replace('_', "-").to_lowercase();
    let mut parte = l.as_str();
    loop {
        if let Some(e) = todos().iter().find(|e| e.windows.iter().any(|w| w == parte)) {
            return e.codigo.as_str();
        }
        match parte.rfind('-') {
            Some(i) => parte = &parte[..i],
            None => return "en",
        }
    }
}

pub fn do_windows() -> &'static str {
    escolher(&locale_so())
}

#[cfg(windows)]
fn locale_so() -> String {
    use windows::Win32::Globalization::GetUserDefaultLocaleName;
    let mut buf = [0u16; 85];
    let n = unsafe { GetUserDefaultLocaleName(&mut buf) };
    if n <= 1 {
        return "en".into();
    }
    String::from_utf16_lossy(&buf[..(n as usize - 1)])
}

#[cfg(not(windows))]
fn locale_so() -> String {
    std::env::var("LANG").unwrap_or_default()
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn mapeia() {
        for (entra, sai) in [
            ("pt-BR", "pt-BR"), ("pt-PT", "pt-PT"), ("pt", "pt-BR"), ("en-GB", "en"), ("de-AT", "de"), ("zh-Hans-CN", "zh-CN"), ("zh-CN", "zh-CN"),
            ("zh-TW", "zh-TW"), ("zh-Hant-HK", "zh-TW"), ("zh-SG", "zh-CN"), ("ja-JP", "ja"), ("ko_KR", "ko"), ("nl-NL", "nl"), ("nb-NO", "no"), ("nn-NO", "no"),
            ("es-ES", "es"), ("es-MX", "es-419"), ("es-419", "es-419"), ("es-US", "es-419"), ("es", "es"), ("fil-PH", "fil"), ("he-IL", "he"), ("ar-SA", "ar"),
            ("fa-IR", "fa"), ("sr-Latn-RS", "sr"), ("hr-HR", "hr"), ("id-ID", "id"), ("uk-UA", "uk"), ("hi-IN", "hi"), ("bn-BD", "bn"), ("th-TH", "th"),
            ("", "en"), ("xx-YY", "en"),
        ] {
            assert_eq!(escolher(entra), sai, "{entra}");
        }
    }
    #[test]
    fn lista_sem_repeticao_e_com_o_basico() {
        let l = suportados();
        assert!(l.len() >= 44, "{}", l.len());
        let mut v = l.clone();
        v.sort();
        v.dedup();
        assert_eq!(v.len(), l.len(), "código repetido");
        // cada locale do Windows pertence a um idioma só
        let mut w: Vec<&String> = todos().iter().flat_map(|e| e.windows.iter()).collect();
        let n = w.len();
        w.sort();
        w.dedup();
        assert_eq!(w.len(), n, "locale repetido");
        for e in todos() {
            assert!(!e.nome.trim().is_empty() && e.nome.len() < 40, "{}", e.codigo);
        }
        // o aviso do WebView2 do índice é o mesmo do arquivo do idioma (rode tools/gerar-idiomas.mjs se isto falhar)
        for e in todos() {
            let t = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../ui/i18n/{}.json", e.codigo))).unwrap_or_else(|_| panic!("falta {}.json", e.codigo));
            let d: std::collections::HashMap<String, String> = serde_json::from_str(&t).unwrap();
            assert_eq!(d["webview.falta"], e.webview, "{}: webview diferente do arquivo do idioma", e.codigo);
            assert!(e.webview.contains("WebView2"), "{}", e.codigo);
        }
        assert_eq!(todos().iter().filter(|e| e.rtl).map(|e| e.codigo.as_str()).collect::<Vec<_>>(), ["ar", "he", "fa"]);
    }
}
