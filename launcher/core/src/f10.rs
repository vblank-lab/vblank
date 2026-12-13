//! O menu F10 do jogo é da pessoa. Tudo o que tem linha nele vai para o `settings.ini` do larp e nunca para o
//! ambiente (com a variável no ambiente o larp trava a linha: `menu.note.fixed_by_env`).
//!
//! O launcher grava o padrão só quando o padrão muda (primeira vez, outra qualidade, outra placa, "voltar ao
//! recomendado"). Entre uma gravação e outra, qualquer valor que a pessoa mude no F10 fica como está; o que difere
//! do que o launcher gravou é uma mudança dela e o launcher a guarda no perfil Personalizado.

use crate::Res;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;

const TEXTO: &str = include_str!("../../dados/f10-env.json");
/// Toda linha do F10 com variável de ambiente, tirada do código do larp por `tools/gerar-f10-linhas.mjs`.
const LINHAS_DO_LARP: &str = include_str!("../../dados/f10-linhas-larp.json");

#[derive(Debug, Deserialize)]
pub struct Linha {
    pub env: String,
    pub chave: String,
    #[serde(default)]
    pub converter: BTreeMap<String, String>,
    #[serde(default)]
    pub valores: Vec<String>,
    pub fonte: String,
}

#[derive(Debug, Deserialize)]
pub struct Padrao {
    pub env: String,
    pub valor: String,
    pub fonte: String,
}

#[derive(Debug, Deserialize)]
pub struct Mapa {
    pub mapa: Vec<Linha>,
    pub padrao: Vec<Padrao>,
}

pub fn mapa() -> &'static Mapa {
    static M: std::sync::OnceLock<Mapa> = std::sync::OnceLock::new();
    M.get_or_init(|| serde_json::from_str(TEXTO).expect("dados/f10-env.json inválido"))
}

/// Separa o ambiente que o larp recebe do que vai para o `settings.ini`: `(ambiente que sobra, linhas do ini)`.
/// Fica no ambiente só o que não tem linha no F10, ou tem um valor que a linha não aceita (anotado na tabela).
pub fn dividir(env: &BTreeMap<String, String>) -> (BTreeMap<String, String>, BTreeMap<String, String>) {
    let m = mapa();
    let mut resto = env.clone();
    let mut ini = BTreeMap::new();
    for p in &m.padrao {
        if resto.get(&p.env).is_some_and(|v| v.trim().eq_ignore_ascii_case(&p.valor)) {
            resto.remove(&p.env);
        }
    }
    for l in &m.mapa {
        let Some(bruto) = resto.get(&l.env) else { continue };
        let v = bruto.trim();
        let v = l.converter.get(&v.to_ascii_lowercase()).map_or(v, String::as_str).to_string();
        let v = if l.valores.is_empty() { v } else { match l.valores.iter().find(|x| x.eq_ignore_ascii_case(&v)) { Some(x) => x.clone(), None => continue } }; // fora do que a linha aceita: fica no ambiente
        if v.is_empty() {
            continue;
        }
        resto.remove(&l.env);
        ini.insert(l.chave.clone(), v);
    }
    if let Some(t) = resto.remove("LARP_TITLE_SETTINGS") {
        for par in t.split(',').filter(|p| !p.trim().is_empty()) {
            if let Some((k, v)) = par.split_once('=') {
                ini.insert(k.trim().to_string(), v.trim().to_string());
            }
        }
    }
    (resto, ini)
}

#[derive(Debug, Deserialize)]
struct LinhasDoLarp {
    linhas: Vec<LinhaDoLarp>,
}
#[derive(Debug, Deserialize)]
struct LinhaDoLarp {
    env: String,
}

/// As variáveis das linhas do F10 que o código do larp declara (`env: Some("...")`), geradas, não escritas à mão.
pub fn variaveis_do_codigo_do_larp() -> Vec<&'static str> {
    static L: std::sync::OnceLock<LinhasDoLarp> = std::sync::OnceLock::new();
    let l = L.get_or_init(|| serde_json::from_str(LINHAS_DO_LARP).expect("dados/f10-linhas-larp.json inválido"));
    l.linhas.iter().map(|x| x.env.as_str()).collect()
}

/// Os nomes de variável que têm linha no F10 (para conferir que nenhum sai no ambiente): as da nossa tabela de
/// conversão e todas as que o código do larp declara.
pub fn variaveis_com_linha() -> Vec<&'static str> {
    let mut v: Vec<&'static str> = mapa().mapa.iter().map(|l| l.env.as_str()).chain(["LARP_TITLE_SETTINGS"]).collect();
    for x in variaveis_do_codigo_do_larp() {
        if !v.contains(&x) {
            v.push(x);
        }
    }
    v
}

/// O valor como o larp o lê, para comparar: sem espaços e maiúsculas; `default` e vazio são a mesma coisa; número é número.
pub fn normalizar_valor(v: &str) -> String {
    let t = v.trim().trim_matches('"').trim().to_ascii_lowercase();
    if t.is_empty() || t == "default" {
        return "default".into();
    }
    match t.parse::<f64>() {
        Ok(n) if n.is_finite() => format!("{n}"),
        _ => t,
    }
}

/// Todas as linhas `chave = valor` do arquivo (a última de cada chave vale, como no larp), já normalizadas.
pub fn pares(texto: &str) -> BTreeMap<String, String> {
    let mut m = BTreeMap::new();
    for linha in texto.trim_start_matches('\u{FEFF}').lines() {
        let t = linha.trim();
        if t.is_empty() || t.starts_with([';', '#', '[']) {
            continue;
        }
        let Some((k, v)) = t.split_once('=') else { continue };
        let v = v.split([';', '#']).next().unwrap_or("");
        m.insert(k.trim().to_ascii_lowercase(), normalizar_valor(v));
    }
    m
}

/// O texto de um arquivo do larp: UTF-16 (pela marca de ordem) ou UTF-8, sem a marca; vazio se não existe.
pub fn ler_texto(p: &Path) -> String {
    let Ok(b) = std::fs::read(p) else { return String::new() };
    if b.starts_with(&[0xFF, 0xFE]) || b.starts_with(&[0xFE, 0xFF]) {
        let le = b[0] == 0xFF;
        let u: Vec<u16> = b[2..].chunks_exact(2).map(|c| if le { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) }).collect();
        return String::from_utf16_lossy(&u);
    }
    String::from_utf8_lossy(&b).trim_start_matches('\u{FEFF}').to_string()
}

/// Prefixo das chaves do `menu_style.ini` (as opções de início do F10, ao lado do `settings.ini`).
pub const MENU: &str = "menu:";

/// As linhas dos dois arquivos do F10 (`settings.ini` e `menu_style.ini`), as do segundo com o prefixo `menu:`.
pub fn pares_da_pasta(pasta: &Path) -> BTreeMap<String, String> {
    let mut m = pares(&ler_texto(&pasta.join("settings.ini")));
    for (k, v) in pares(&ler_texto(&pasta.join("menu_style.ini"))) {
        m.insert(format!("{MENU}{k}"), v);
    }
    m
}

/// O que a pessoa mudou desde que o launcher gravou: chaves cujo valor de agora difere do da gravação (`base`; chave
/// ausente na gravação = `default`). O larp reescrever o arquivo (ordem, formato, `default` explícito) não conta.
pub fn comparar(agora: &BTreeMap<String, String>, base: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let mut m = BTreeMap::new();
    for (k, v) in agora {
        let antes = base.get(k).map_or("default", String::as_str);
        if normalizar_valor(v) != normalizar_valor(antes) {
            m.insert(k.clone(), v.clone());
        }
    }
    // linha que sumiu: voltou ao padrão do larp
    for (k, antes) in base {
        if !agora.contains_key(k) && normalizar_valor(antes) != "default" {
            m.insert(k.clone(), "default".into());
        }
    }
    m
}

pub fn mudancas(texto: &str, base: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    comparar(&pares(texto), base)
}

/// Grava `chave = valor` nos arquivos, mantendo as outras linhas e os comentários. Só reescreve o que mudou.
pub fn gravar(pasta: &Path, pares: &BTreeMap<String, String>) -> Res<()> {
    std::fs::create_dir_all(pasta)?;
    for (arquivo, prefixo) in [("settings.ini", ""), ("menu_style.ini", MENU)] {
        let todos: Vec<_> = pares.iter().filter(|(k, _)| if prefixo.is_empty() { !k.starts_with(MENU) } else { k.starts_with(prefixo) }).collect();
        if todos.is_empty() {
            continue;
        }
        let arq = pasta.join(arquivo);
        let original = ler_texto(&arq);
        let mut texto = original.clone();
        for (k, v) in todos {
            texto = crate::personalizado::ini_definir(&texto, k.strip_prefix(prefixo).unwrap_or(k), v);
        }
        if texto != original || !arq.is_file() {
            let novo = pasta.join(format!("{arquivo}.new"));
            std::fs::write(&novo, &texto)?;
            std::fs::rename(&novo, &arq)?;
        }
    }
    Ok(())
}

/// O que gravar agora, dada a gravação anterior: o desejado, e `default` para o que a gravação anterior tinha e o
/// desejado não tem (Fiel e Leve nunca herdam o que sobrou do Personalizado).
pub fn plano(desejado: &BTreeMap<String, String>, anterior: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let mut p = desejado.clone();
    for k in anterior.keys() {
        p.entry(k.clone()).or_insert_with(|| "default".into());
    }
    p
}

/// A identidade do que o launcher quer no arquivo: muda quando o padrão muda (e só então o launcher grava de novo).
pub fn contexto(perfil: &str, desejado: &BTreeMap<String, String>) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for (k, v) in desejado {
        for b in k.bytes().chain([0]).chain(v.bytes()).chain([1]) {
            h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        }
    }
    format!("{perfil}:{h:016x}")
}

#[cfg(test)]
mod testes {
    use super::*;

    fn env(p: &[(&str, &str)]) -> BTreeMap<String, String> {
        p.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }
    fn m(p: &[(&str, &str)]) -> BTreeMap<String, String> {
        env(p)
    }

    #[test]
    fn a_tabela_le_e_cada_linha_tem_fonte() {
        assert!(mapa().mapa.len() >= 10 && mapa().mapa.iter().all(|l| !l.fonte.is_empty() && !l.chave.is_empty()));
        assert!(mapa().padrao.iter().all(|p| !p.fonte.is_empty()));
    }

    #[test]
    fn o_que_tem_linha_no_f10_vai_para_o_ini() {
        let (resto, ini) = dividir(&env(&[
            ("LARP_UPSCALER", "fsr"),
            ("LARP_UPSCALER_SCALE", "Balanced"),
            ("LARP_FRAME_RATE", "30"),
            ("LARP_SHARPENING", "0"),
            ("LARP_DISPLAY_MODE", "borderless"),
            ("LARP_FRAME_GENERATOR", "fsr"),
            ("LARP_PROMPTS", "auto"),
            ("LARP_DS_TRIGGERS", "1"),
            ("LARP_FSR_VERSION", "3"),
            ("LARP_WAIT_SPIN_US", "50"),
            ("LARP_TITLE_SETTINGS", "shadow_particle_shadows=off, fur_display_quality=low"),
        ]));
        assert_eq!(
            ini,
            m(&[("upscaler", "fsr"), ("upscaler_mode", "balanced"), ("frame_rate", "30"), ("upscaler_sharpening", "off"), ("menu:display_mode", "borderless"), ("frame_generator", "fsr"), ("shadow_particle_shadows", "off"), ("fur_display_quality", "low")])
        );
        // sem linha no F10: continua no ambiente. Os dois "padrão" saem sem mudar nada.
        assert_eq!(resto, env(&[("LARP_FSR_VERSION", "3"), ("LARP_WAIT_SPIN_US", "50")]));
    }

    #[test]
    fn valor_que_a_linha_nao_aceita_continua_no_ambiente() {
        let (resto, ini) = dividir(&env(&[("LARP_UPSCALER_SCALE", "ultra quality"), ("LARP_FRAME_RATE", "50"), ("LARP_FRAME_RATE_X", "1")]));
        assert!(ini.is_empty());
        assert_eq!(resto.len(), 3);
    }

    #[test]
    fn a_lista_do_codigo_do_larp_nao_esta_velha() {
        let g = variaveis_do_codigo_do_larp();
        assert!(g.len() >= 19, "{g:?}");
        // as que o launcher converte para o ini existem na lista gerada, ou são de uma versão anterior do larp (anotadas)
        for v in ["LARP_CROWD_DENSITY", "LARP_TRAFFIC_DENSITY", "LARP_UPSCALER", "LARP_FRAME_RATE", "LARP_SHARPENING"] {
            assert!(g.contains(&v), "{v} sumiu do código do larp");
            assert!(mapa().mapa.iter().any(|l| l.env == v), "{v} tem linha no F10 e não tem conversão para o ini");
        }
    }

    #[test]
    fn densidade_de_multidao_e_transito_vai_para_o_ini_com_o_texto_da_escolha() {
        let (resto, ini) = dividir(&env(&[("LARP_CROWD_DENSITY", "0.5"), ("LARP_TRAFFIC_DENSITY", "0.5"), ("LARP_POPULATION_LIVE", "1")]));
        assert_eq!(ini.get("crowd_density").map(String::as_str), Some("50%"));
        assert_eq!(ini.get("traffic_density").map(String::as_str), Some("50%"));
        // sem linha no F10: continua no ambiente (e é ele que põe os ganchos da população no início)
        assert_eq!(resto.get("LARP_POPULATION_LIVE").map(String::as_str), Some("1"));
        assert!(!resto.contains_key("LARP_CROWD_DENSITY") && !resto.contains_key("LARP_TRAFFIC_DENSITY"));
        // o larp reescreve "0.5" como "50%" (texto da escolha): não é mudança da pessoa
        let base = m(&[("crowd_density", "50%")]);
        assert!(mudancas("crowd_density = 50%\n", &base).is_empty());
    }

    #[test]
    fn nenhuma_variavel_com_linha_no_f10_sobra_no_ambiente_dos_perfis() {
        use crate::perfis::Perfis;
        let p = Perfis::de_texto(include_str!("../../dados/perfis.json")).unwrap();
        for id in ["fiel", "leve", "media", "maxima"] {
            for fsr4 in [true, false] {
                let (resto, _) = dividir(&p.env_de(id, fsr4).unwrap());
                // Exceção justificada: Média e Máxima (guardadas, escondidas na tela) usam densidade 0.35 e 0.2, que não são
                // escolha da linha do F10 (0, 10, 25, 40, 50, 65...); o ini só aceita escolha, então o valor fica no ambiente.
                let excecao = |v: &str| matches!(id, "media" | "maxima") && matches!(v, "LARP_CROWD_DENSITY" | "LARP_TRAFFIC_DENSITY");
                let proibidas: Vec<_> = variaveis_com_linha().into_iter().filter(|v| resto.contains_key(*v) && !excecao(v)).collect();
                assert!(proibidas.is_empty(), "{id}: {proibidas:?} ainda no ambiente");
            }
        }
    }

    #[test]
    fn so_conta_o_que_difere_do_que_o_launcher_gravou() {
        let base = m(&[("upscaler", "fsr"), ("frame_rate", "30"), ("upscaler_sharpening", "off")]);
        // o larp reescreveu o arquivo: ordem, maiúsculas, número com outro formato, `default` explícito, linhas dele
        let reescrito = "; larp\n[picture]\nframe_rate = 30.0\nUPSCALER = FSR\nupscaler_sharpening = OFF ; off\nreflex = default\nlanguage = default\n";
        assert!(mudancas(reescrito, &base).is_empty(), "{:?}", mudancas(reescrito, &base));
        // a pessoa mexeu no F10
        let mexeu = "[picture]\nframe_rate = 60\nupscaler = fsr\nupscaler_sharpening = 0.3\nreflex = on\n";
        assert_eq!(mudancas(mexeu, &base), m(&[("frame_rate", "60"), ("upscaler_sharpening", "0.3"), ("reflex", "on")]));
        // linha apagada = voltou ao padrão
        assert_eq!(mudancas("[picture]\nupscaler = fsr\n", &base).get("frame_rate").map(String::as_str), Some("default"));
    }

    #[test]
    fn grava_so_o_pedido_e_guarda_o_resto() {
        let d = std::env::temp_dir().join(format!("vblank-f10-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("settings.ini"), "; meu comentário\n[picture]\nexposure = 0.5\nreflex = on\n\n[x]\nfoo = bar\n").unwrap();
        gravar(&d, &m(&[("upscaler", "fsr"), ("reflex", "default")])).unwrap();
        let t = std::fs::read_to_string(d.join("settings.ini")).unwrap();
        assert!(t.contains("; meu comentário") && t.contains("exposure = 0.5") && t.contains("foo = bar"), "{t}");
        assert_eq!(pares(&t).get("upscaler").map(String::as_str), Some("fsr"));
        assert_eq!(pares(&t).get("reflex").map(String::as_str), Some("default"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn plano_volta_ao_padrao_o_que_o_desejado_nao_tem() {
        let p = plano(&m(&[("upscaler", "fsr")]), &m(&[("upscaler", "dlss"), ("frame_generation", "3x")]));
        assert_eq!(p, m(&[("upscaler", "fsr"), ("frame_generation", "default")]));
    }

    #[test]
    fn contexto_muda_so_quando_o_desejado_muda() {
        let a = m(&[("upscaler", "fsr"), ("frame_rate", "30")]);
        assert_eq!(contexto("fiel", &a), contexto("fiel", &a.clone()));
        assert_ne!(contexto("fiel", &a), contexto("leve", &a));
        assert_ne!(contexto("fiel", &a), contexto("fiel", &m(&[("upscaler", "dlss"), ("frame_rate", "30")])));
    }

    #[test]
    fn f10_do_jogo_muda_o_ini_e_o_launcher_nao_sobrescreve() {
        // perfil -> ini -> mudança simulada do F10 -> reabrir -> mudança mantida
        let d = std::env::temp_dir().join(format!("vblank-f10b-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let desejado = m(&[("upscaler", "fsr"), ("frame_rate", "30")]);
        let ctx = contexto("leve", &desejado);
        gravar(&d, &plano(&desejado, &BTreeMap::new())).unwrap();
        // a pessoa mexe no jogo
        let t = std::fs::read_to_string(d.join("settings.ini")).unwrap();
        std::fs::write(d.join("settings.ini"), crate::personalizado::ini_definir(&t, "frame_rate", "60")).unwrap();
        // reabre: mesmo desejado, mesmo contexto: nada é gravado, a mudança é percebida
        assert_eq!(ctx, contexto("leve", &desejado));
        let t2 = std::fs::read_to_string(d.join("settings.ini")).unwrap();
        assert_eq!(mudancas(&t2, &desejado), m(&[("frame_rate", "60")]));
        assert_eq!(pares(&t2).get("frame_rate").map(String::as_str), Some("60"));
        let _ = std::fs::remove_dir_all(&d);
    }
}
