//! Perfil "Personalizado": a pessoa parte do Fiel 1:1 ou da Leve e muda as configurações rápidas
//! (console, resolução, upscaler, geração de quadros, limite de FPS, ray tracing, Reflex, Anti-Lag 2).
//!
//! Regras (estudo\launcher-personalizado.md):
//! - nunca oferecer o que não funciona: opção indisponível aparece apagada, com o motivo em uma linha;
//! - a escolha inicial da geração de quadros e do gerador vai para o `settings.ini` do larp, nunca para o ambiente
//!   (com a variável no ambiente o larp trava a linha no menu F10 e o F11 do jogo: `fixed_by_env`);
//! - FSR gera só 2x; de 3x a 6x o gerador é o MVFG (qualquer placa) ou o DLSS com o desbloqueio embutido do larp
//!   (RTX 40 e 50). Nunca baixamos nem distribuímos DLL de terceiros;
//! - sem XeSS (a build ainda não tem);
//! - ray tracing desligado é `LARP_RAY_TRACING=lite`, nunca `off` (deixa lixo na tela);
//! - Fiel e Leve não mudam: este módulo só atua quando o perfil escolhido é `personalizado`.

use crate::perfis::Perfis;
use crate::sistema::{AMD, INTEL, NVIDIA};
use crate::{Erro, Res};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

pub const ID: &str = "personalizado";

/// De onde o Personalizado parte.
pub const PARTIR_DE: [&str; 2] = ["fiel", "leve"];
pub const CONSOLES: [&str; 2] = ["series-s", "series-x"];
pub const RESOLUCOES: [&str; 8] = ["auto", "720p", "936p", "1080p", "1440p", "4k", "3440x1440", "5120x1440"];
pub const UPSCALERS: [&str; 5] = ["auto", "dlss", "fsr4", "fsr3", "off"];
pub const QUALIDADES: [&str; 7] = ["auto", "nativo", "ultra_qualidade", "qualidade", "equilibrado", "desempenho", "ultra_desempenho"];
pub const FPS: [&str; 6] = ["auto", "20", "30", "40", "50", "60"];
pub const FGS: [&str; 6] = ["off", "2x", "3x", "4x", "5x", "6x"];
pub const GERADORES: [&str; 4] = ["auto", "dlss", "fsr", "mvfg"];
pub const REFLEXES: [&str; 4] = ["auto", "off", "on", "boost"];
pub const ANTILAGS: [&str; 3] = ["auto", "off", "on"];

/// O que a placa e os arquivos instalados permitem.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Hardware {
    pub fabricante: u32,
    pub nome: String,
    pub fsr4: bool,
    /// a placa divide a memória com o processador
    pub integrada: bool,
    /// a placa não tem ray tracing por hardware (DXR nível 0); as linhas de ray tracing do F10 não servem a ela
    pub sem_rt: bool,
    /// `nvngx_dlss.dll` (upscaler DLSS) está na pasta `dlss` da build
    pub dlss_upscaler: bool,
    /// `nvngx_dlssg.dll` (geração de quadros DLSS) está lá
    pub dlss_fg: bool,
    /// memória de vídeo da placa em MB (0: não deu para ler)
    pub vram_mb: u64,
    /// "Otimizações do motor" ligadas (padrão em toda placa; `padroes::OTIMIZACOES_MOTOR` e `OTIMIZACOES_SO_AMD`)
    pub extras: bool,
}

impl Hardware {
    pub fn nvidia(&self) -> bool {
        self.fabricante == NVIDIA
    }
    pub fn amd(&self) -> bool {
        self.fabricante == AMD
    }
    pub fn rtx(&self) -> bool {
        self.nvidia() && self.nome.to_ascii_uppercase().contains("RTX")
    }
    /// A série da RTX (20, 30, 40, 50) pelo nome ("GeForce RTX 4070 Ti" é 40); `None` se não der para dizer.
    pub fn serie_rtx(&self) -> Option<u32> {
        if !self.rtx() {
            return None;
        }
        let n = self.nome.to_ascii_uppercase();
        let depois = &n[n.find("RTX")? + 3..];
        let digitos: String = depois.trim_start().chars().take_while(char::is_ascii_digit).collect();
        if n.contains("BLACKWELL") {
            return Some(50);
        }
        if digitos.len() != 4 {
            return None;
        }
        // placas de trabalho: "RTX 5000 Ada" é da geração 40 e "RTX PRO 6000 Blackwell" da 50
        if n.contains(" ADA") {
            return Some(40);
        }
        let serie = digitos.parse::<u32>().ok()? / 100;
        [20, 30, 40, 50].contains(&serie).then_some(serie)
    }
    /// O desbloqueio embutido do larp (`LARP_MFG_UNLOCKER`) só existe para RTX 40 e 50.
    pub fn aceita_desbloqueio(&self) -> bool {
        matches!(self.serie_rtx(), Some(40 | 50))
    }
    /// Placa que ainda não tivemos para testar (NVIDIA e Intel).
    pub fn pouco_testada(&self) -> bool {
        (self.fabricante == NVIDIA || self.fabricante == INTEL) && !crate::padroes::ja_testamos(&self.nome)
    }
}

/// Lê os arquivos da NVIDIA que o larp procura em `<build>\bin\dlss`.
pub fn hardware(fabricante: u32, nome: &str, fsr4: bool, pasta_dlss: &Path) -> Hardware {
    Hardware { fabricante, nome: nome.to_string(), fsr4, integrada: false, sem_rt: false, dlss_upscaler: pasta_dlss.join("nvngx_dlss.dll").is_file(), dlss_fg: pasta_dlss.join("nvngx_dlssg.dll").is_file(), vram_mb: 0, extras: true }
}

/// As escolhas da pessoa. Texto simples, para o arquivo do launcher e para a interface.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Escolhas {
    pub partir_de: String,
    pub console: String,
    pub resolucao: String,
    pub upscaler: String,
    pub qualidade: String,
    pub fps: String,
    pub fg: String,
    pub gerador: String,
    /// `true` = ray tracing como a base (ligado); `false` = `lite`
    pub rt: bool,
    pub reflex: String,
    pub antilag2: String,
    /// desbloqueio de 3x a 6x (embutido no larp; RTX 40 e 50)
    pub mfg: bool,
}

impl Escolhas {
    /// Tudo no automático, partindo de `partir_de`.
    pub fn padrao(partir_de: &str) -> Self {
        let p = if PARTIR_DE.contains(&partir_de) { partir_de } else { "leve" };
        Escolhas {
            partir_de: p.into(),
            console: "series-s".into(),
            resolucao: "auto".into(),
            upscaler: "auto".into(),
            qualidade: "auto".into(),
            fps: "auto".into(),
            fg: "off".into(),
            gerador: "auto".into(),
            rt: true,
            reflex: "auto".into(),
            antilag2: "auto".into(),
            mfg: false,
        }
    }
}

/// Uma opção de uma linha da tela.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Opcao {
    pub id: String,
    pub ok: bool,
    /// chave de texto da razão (só quando `ok` é falso)
    pub motivo: Option<&'static str>,
    /// "experimental" quando a combinação ainda não foi validada jogando
    pub selo: Option<&'static str>,
    /// a nossa recomendação para esta placa
    pub recomendado: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Linha {
    pub id: &'static str,
    pub visivel: bool,
    pub escolhido: String,
    /// qual opção o "Automático" desta linha usa neste PC (`None`: a linha não tem automático, ou quem decide é o jogo)
    pub usa: Option<&'static str>,
    pub opcoes: Vec<Opcao>,
}

/// O que o automático faz de verdade. Upscaler e FPS saem do ambiente que o launcher monta (`aplicar`); os outros são o
/// padrão do larp (crates/larp-game/src/settings.rs: escala `performance`, Reflex `on`, Anti-Lag 2 `off`, gerador "DLSS where
/// the card has it, else FSR"). A resolução fica de fora: no automático, quem escolhe é o jogo.
fn usa_no_automatico(hw: &Hardware, e: &Escolhas, linha: &str) -> Option<&'static str> {
    match linha {
        "upscaler" => Some(crate::padroes::padrao(hw).upscaler),
        "qualidade" => Some("desempenho"),
        "fps" => Some("30"),
        "gerador" if fg_num(&e.fg) >= 3 => Some("mvfg"),
        "gerador" if hw.aceita_desbloqueio() && hw.dlss_fg => Some("dlss"),
        "gerador" => Some("fsr"),
        "reflex" if hw.nvidia() => Some("on"),
        "antilag2" if hw.amd() => Some("off"),
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Painel {
    pub linhas: Vec<Linha>,
    /// chaves de aviso a mostrar
    pub avisos: Vec<&'static str>,
    /// alguma escolha muda os shaders: o preparo pode ser refeito (10 a 40 minutos)
    pub refaz_shaders: bool,
    /// a placa é NVIDIA ou Intel: ainda não tivemos uma para testar
    pub pouco_testada: bool,
    pub escolhas: Escolhas,
}

fn op(id: &str, ok: bool, motivo: &'static str) -> Opcao {
    Opcao { id: id.into(), ok, motivo: (!ok).then_some(motivo), selo: None, recomendado: false }
}

fn selo(mut o: Opcao, s: &'static str) -> Opcao {
    o.selo = Some(s);
    o
}

fn rec(mut o: Opcao, r: bool) -> Opcao {
    o.recomendado = r;
    o
}

fn fg_num(fg: &str) -> u8 {
    fg.trim_end_matches('x').parse().unwrap_or(0)
}

/// Qual gerador vai gerar: o escolhido, ou (no automático) o MVFG de 3x a 6x; de 2x o larp escolhe.
fn gerador_efetivo(e: &Escolhas) -> Option<&str> {
    match e.gerador.as_str() {
        "auto" if fg_num(&e.fg) >= 3 => Some("mvfg"),
        "auto" => None,
        g => Some(g),
    }
}

/// A primeira regra quebrada pelas escolhas, como chave de texto (`None`: está tudo certo).
pub fn problema(hw: &Hardware, e: &Escolhas) -> Option<&'static str> {
    let valido = |lista: &[&str], v: &str| lista.contains(&v);
    if !valido(&PARTIR_DE, &e.partir_de)
        || !valido(&CONSOLES, &e.console)
        || !valido(&RESOLUCOES, &e.resolucao)
        || !valido(&UPSCALERS, &e.upscaler)
        || !valido(&QUALIDADES, &e.qualidade)
        || !valido(&FPS, &e.fps)
        || !valido(&FGS, &e.fg)
        || !valido(&GERADORES, &e.gerador)
        || !valido(&REFLEXES, &e.reflex)
        || !valido(&ANTILAGS, &e.antilag2)
    {
        return Some("pers.motivo.valor_invalido");
    }
    let n = fg_num(&e.fg);
    if e.upscaler == "dlss" {
        if !hw.rtx() {
            return Some("pers.motivo.so_nvidia_rtx");
        }
        if !hw.dlss_upscaler {
            return Some("pers.motivo.sem_arquivos_nvidia");
        }
    }
    if e.upscaler == "fsr4" && !hw.fsr4 {
        return Some("pers.motivo.sem_fsr4");
    }
    if n > 0 && e.upscaler == "off" {
        return Some("pers.motivo.precisa_upscaler");
    }
    match gerador_efetivo(e) {
        Some("fsr") if n >= 3 => return Some("pers.motivo.fsr_so_2x"),
        Some("dlss") => {
            if !hw.rtx() {
                return Some("pers.motivo.so_nvidia_rtx");
            }
            if !hw.dlss_fg {
                return Some("pers.motivo.sem_arquivos_nvidia");
            }
            if n >= 3 && !(hw.aceita_desbloqueio() && e.mfg) {
                return Some("pers.motivo.dlss_precisa_desbloqueio");
            }
        }
        _ => {}
    }
    if e.reflex != "auto" && !hw.nvidia() {
        return Some("pers.motivo.so_nvidia");
    }
    if e.antilag2 != "auto" && !hw.amd() {
        return Some("pers.motivo.so_amd");
    }
    if e.mfg && !hw.aceita_desbloqueio() {
        return Some("pers.motivo.so_rtx_40_50");
    }
    if e.mfg && !hw.dlss_fg {
        return Some("pers.motivo.sem_arquivos_nvidia");
    }
    None
}

/// Conserta escolhas que não valem mais (placa trocada, arquivo que sumiu, arquivo antigo): o que quebra volta
/// para o automático. Nunca devolve algo que `problema` recuse.
pub fn normalizar(hw: &Hardware, e: &Escolhas) -> Escolhas {
    let mut n = e.clone();
    let em = |lista: &[&str], v: &str, padrao: &str| if lista.contains(&v) { v.to_string() } else { padrao.to_string() };
    n.partir_de = em(&PARTIR_DE, &n.partir_de, "leve");
    n.console = em(&CONSOLES, &n.console, "series-s");
    n.resolucao = em(&RESOLUCOES, &n.resolucao, "auto");
    n.upscaler = em(&UPSCALERS, &n.upscaler, "auto");
    n.qualidade = em(&QUALIDADES, &n.qualidade, "auto");
    n.fps = em(&FPS, &n.fps, "auto");
    n.fg = em(&FGS, &n.fg, "off");
    n.gerador = em(&GERADORES, &n.gerador, "auto");
    n.reflex = em(&REFLEXES, &n.reflex, "auto");
    n.antilag2 = em(&ANTILAGS, &n.antilag2, "auto");
    // cada passo desfaz o que depende do anterior; no máximo 8 voltas (cada uma só volta ao automático)
    for _ in 0..8 {
        let Some(m) = problema(hw, &n) else { break };
        match m {
            "pers.motivo.so_nvidia_rtx" | "pers.motivo.sem_arquivos_nvidia" | "pers.motivo.sem_fsr4" if n.upscaler == "dlss" || n.upscaler == "fsr4" => n.upscaler = "auto".into(),
            "pers.motivo.precisa_upscaler" => n.fg = "off".into(),
            "pers.motivo.fsr_so_2x" | "pers.motivo.dlss_precisa_desbloqueio" | "pers.motivo.so_nvidia_rtx" | "pers.motivo.sem_arquivos_nvidia" if n.gerador != "auto" => n.gerador = "auto".into(),
            "pers.motivo.so_nvidia" => n.reflex = "auto".into(),
            "pers.motivo.so_amd" => n.antilag2 = "auto".into(),
            _ => n.mfg = false,
        }
    }
    n
}

/// A nossa recomendação por linha, para a placa.
pub fn recomendado(hw: &Hardware) -> Escolhas {
    let mut e = Escolhas::padrao("leve");
    e.upscaler = crate::padroes::padrao(hw).upscaler.into();
    e
}

/// A tela inteira: cada linha, cada opção (ligada ou apagada com o motivo), os avisos.
pub fn painel(hw: &Hardware, escolhas: &Escolhas) -> Painel {
    let e = normalizar(hw, escolhas);
    let n = fg_num(&e.fg);
    let r = recomendado(hw);
    let mut linhas = Vec::new();
    let mut linha = |id: &'static str, visivel: bool, escolhido: &str, opcoes: Vec<Opcao>| {
        linhas.push(Linha { id, visivel, escolhido: escolhido.to_string(), usa: usa_no_automatico(hw, &e, id), opcoes });
    };

    linha("console", true, &e.console, CONSOLES.iter().map(|c| rec(op(c, true, ""), *c == "series-s")).collect());
    linha("resolucao", true, &e.resolucao, RESOLUCOES.iter().map(|c| rec(op(c, true, ""), *c == "auto")).collect());

    let up = UPSCALERS.iter().map(|c| {
        let o = match *c {
            "dlss" if !hw.rtx() => op(c, false, "pers.motivo.so_nvidia_rtx"),
            "dlss" if !hw.dlss_upscaler => op(c, false, "pers.motivo.sem_arquivos_nvidia"),
            "dlss" => selo(op(c, true, ""), "experimental"),
            "fsr4" if !hw.fsr4 => op(c, false, "pers.motivo.sem_fsr4"),
            "off" if n > 0 => op(c, false, "pers.motivo.desligue_fg"),
            _ => op(c, true, ""),
        };
        // "automático" é o que a base já faz (FSR 4 onde a placa tem, senão FSR 3); a recomendação marca a opção explícita
        rec(o, *c == r.upscaler || (*c == "auto" && r.upscaler != "dlss"))
    });
    linha("upscaler", true, &e.upscaler, up.collect());
    linha("qualidade", e.upscaler != "off", &e.qualidade, QUALIDADES.iter().map(|c| rec(op(c, true, ""), *c == "auto")).collect());
    linha("fps", true, &e.fps, FPS.iter().map(|c| rec(op(c, true, ""), *c == "auto")).collect());

    let fg = FGS.iter().map(|c| {
        let k = fg_num(c);
        let o = if k > 0 && e.upscaler == "off" { op(c, false, "pers.motivo.precisa_upscaler") } else { op(c, true, "") };
        let o = if k >= 3 { selo(o, "experimental") } else { o };
        rec(o, *c == "off")
    });
    linha("fg", true, &e.fg, fg.collect());

    let ger = GERADORES.iter().map(|c| {
        let o = match *c {
            "dlss" if !hw.rtx() => op(c, false, "pers.motivo.so_nvidia_rtx"),
            "dlss" if !hw.dlss_fg => op(c, false, "pers.motivo.sem_arquivos_nvidia"),
            "dlss" if n >= 3 && !(hw.aceita_desbloqueio() && e.mfg) => op(c, false, "pers.motivo.dlss_precisa_desbloqueio"),
            "dlss" => selo(op(c, true, ""), "experimental"),
            "fsr" if n >= 3 => op(c, false, "pers.motivo.fsr_so_2x"),
            "mvfg" => selo(op(c, true, ""), "experimental"),
            _ => op(c, true, ""),
        };
        rec(o, *c == "auto")
    });
    linha("gerador", n > 0, &e.gerador, ger.collect());

    let rt = ["on", "off"].map(|c| {
        let o = op(c, true, "");
        let o = if c == "off" { selo(o, "experimental") } else { o };
        rec(o, c == "on")
    });
    linha("rt", true, if e.rt { "on" } else { "off" }, rt.to_vec());

    let refl = REFLEXES.iter().map(|c| {
        let o = if *c != "auto" && !hw.nvidia() { op(c, false, "pers.motivo.so_nvidia") } else { op(c, true, "") };
        rec(if *c != "auto" && hw.nvidia() { selo(o, "experimental") } else { o }, *c == "auto")
    });
    linha("reflex", hw.nvidia(), &e.reflex, refl.collect());

    let anti = ANTILAGS.iter().map(|c| {
        let o = if *c != "auto" && !hw.amd() { op(c, false, "pers.motivo.so_amd") } else { op(c, true, "") };
        rec(o, *c == "auto")
    });
    linha("antilag2", hw.amd(), &e.antilag2, anti.collect());

    // só o que o nosso larp suporta: RTX 40 e 50 (o anúncio de RTX 20/30 de outros programas não está na nossa documentação)
    let mfg = ["off", "on"].map(|c| {
        let o = if c == "on" && !hw.dlss_fg { op(c, false, "pers.motivo.sem_arquivos_nvidia") } else { op(c, true, "") };
        rec(if c == "on" { selo(o, "experimental") } else { o }, c == "off")
    });
    linha("mfg", hw.aceita_desbloqueio(), if e.mfg { "on" } else { "off" }, mfg.to_vec());

    let mut avisos = Vec::new();
    if n >= 3 {
        avisos.push("pers.aviso.fg_base_baixa");
    }
    // Series X pede mais memória de vídeo (larp #6272): abaixo de 15,5 GB (ou sem saber) o aviso aparece; nada é ligado sozinho
    if e.console == "series-x" && (hw.vram_mb == 0 || hw.vram_mb < 15 * 1024 + 512) {
        avisos.push("pers.aviso.series_x");
    }
    if e.upscaler == "dlss" || e.gerador == "dlss" || e.mfg {
        avisos.push("pers.aviso.nvidia_experimental");
    }
    let refaz = refaz_shaders(&e);
    if refaz {
        avisos.push("pers.aviso.shaders");
    }
    Painel { linhas, avisos, refaz_shaders: refaz, pouco_testada: hw.pouco_testada(), escolhas: e }
}

/// Uma linha do `settings.ini` que a pessoa mudou no F10 e que o Personalizado já tem na tela rápida: passa para a escolha
/// dela (`true`) em vez de ficar guardada à parte. `default` volta a linha ao automático. O que não cabe (FSR 3 ou 4, por
/// exemplo, que o ini chama só de `fsr`) devolve `false` e o chamador guarda a linha como está.
pub fn aplicar_mudanca_rapida(e: &mut Escolhas, chave: &str, valor: &str) -> bool {
    let v = valor.trim().to_ascii_lowercase();
    let auto = v == "default";
    match chave {
        "frame_generation" if FGS.contains(&v.as_str()) || auto => e.fg = if auto { "off".into() } else { v },
        "frame_generator" if ["dlss", "fsr", "mvfg"].contains(&v.as_str()) || auto => e.gerador = if auto { "auto".into() } else { v },
        "frame_rate" if ["30", "40", "60"].contains(&v.as_str()) || auto => e.fps = if auto { "auto".into() } else { v },
        "reflex" if ["off", "on", "boost"].contains(&v.as_str()) || auto => e.reflex = if auto { "auto".into() } else { v },
        "antilag2" if ["off", "on"].contains(&v.as_str()) || auto => e.antilag2 = if auto { "auto".into() } else { v },
        "upscaler" if ["off", "dlss"].contains(&v.as_str()) || auto => e.upscaler = if auto { "auto".into() } else { v },
        "upscaler_mode" if auto => e.qualidade = "auto".into(),
        "upscaler_mode" => match QUALIDADES.iter().find(|q| escala_larp(q) == Some(v.as_str())) {
            Some(q) => e.qualidade = (*q).into(),
            None => return false,
        },
        "resolution" if auto => e.resolucao = "auto".into(),
        "resolution" => match RESOLUCOES.iter().find(|r| resolucao_larp(r) == Some(v.as_str())) {
            Some(r) => e.resolucao = (*r).into(),
            None => return false,
        },
        _ => return false,
    }
    true
}

/// Console, resolução e ray tracing entram na identidade do cache de shaders do larp (a tabela `F` de
/// estudo\cache-shaders-e-build.md: `LARP_RESOLUTION`, `LARP_RAY_TRACING`); o console se trata do mesmo jeito até alguém medir.
/// Upscaler, qualidade, limite de FPS, geração de quadros, Reflex e Anti-Lag 2 saem da chave (classe `R`).
pub fn refaz_shaders(e: &Escolhas) -> bool {
    e.console != "series-s" || e.resolucao != "auto" || !e.rt
}

/// O nome que a marca de "preparado" usa no lugar do perfil: cada combinação que muda os shaders é preparada uma vez.
pub fn chave_cache(e: &Escolhas) -> String {
    format!("{ID}_{}_{}_{}_{}", e.partir_de, e.console, e.resolucao, if e.rt { "rt" } else { "lite" })
}

/// O que o jogo recebe: ambiente, argumento do console e as linhas do `settings.ini`.
#[derive(Debug, Clone, PartialEq)]
pub struct Aplicado {
    pub env: BTreeMap<String, String>,
    pub console: String,
    /// `(chave, valor)` do `settings.ini` do larp (seção `[picture]`)
    pub ini: Vec<(&'static str, String)>,
    pub chave_cache: String,
}

fn resolucao_larp(r: &str) -> Option<&'static str> {
    Some(match r {
        "720p" => "1280x720",
        "936p" => "1664x936",
        "1080p" => "1920x1080",
        "1440p" => "2560x1440",
        "4k" => "3840x2160",
        "3440x1440" => "3440x1440",
        "5120x1440" => "5120x1440",
        _ => return None,
    })
}

fn escala_larp(q: &str) -> Option<&'static str> {
    Some(match q {
        "nativo" => "native",
        "ultra_qualidade" => "ultra quality",
        "qualidade" => "quality",
        "equilibrado" => "balanced",
        "desempenho" => "performance",
        "ultra_desempenho" => "ultra performance",
        _ => return None,
    })
}

/// Monta o que vai para o jogo. Recusa escolha que `problema` recusa.
pub fn aplicar(perfis: &Perfis, hw: &Hardware, e: &Escolhas) -> Res<Aplicado> {
    if let Some(m) = problema(hw, e) {
        return Err(Erro::novo("perfis", m));
    }
    let mut env = crate::padroes::env_base(perfis, &e.partir_de, hw)?;
    // o gerador vai para o settings.ini: no ambiente ele travaria a linha do menu F10 (e a geração, o F11)
    env.remove("LARP_FRAME_GENERATOR");
    env.remove("LARP_FRAME_GENERATION");
    if let Some(r) = resolucao_larp(&e.resolucao) {
        env.insert("LARP_RESOLUTION".into(), r.into());
    }
    match e.upscaler.as_str() {
        "dlss" => {
            env.insert("LARP_UPSCALER".into(), "dlss".into());
        }
        "fsr4" | "fsr3" => {
            env.insert("LARP_UPSCALER".into(), "fsr".into());
            env.insert("LARP_FSR_VERSION".into(), e.upscaler.trim_start_matches("fsr").into());
        }
        "off" => {
            env.insert("LARP_UPSCALER".into(), "off".into());
        }
        _ => {}
    }
    if let Some(s) = escala_larp(&e.qualidade) {
        env.insert("LARP_UPSCALER_SCALE".into(), s.into());
    }
    if e.fps != "auto" {
        env.insert("LARP_FRAME_RATE".into(), e.fps.clone());
    }
    if e.reflex != "auto" {
        env.insert("LARP_REFLEX".into(), e.reflex.clone());
    }
    if e.antilag2 != "auto" {
        env.insert("LARP_ANTILAG2".into(), e.antilag2.clone());
    }
    if e.mfg {
        env.insert("LARP_MFG_UNLOCKER".into(), "1".into());
    }
    if !e.rt {
        env.insert("LARP_RAY_TRACING".into(), "lite".into());
    }
    let ini = vec![("frame_generation", e.fg.clone()), ("frame_generator", gerador_efetivo(e).unwrap_or("default").to_string())];
    Ok(Aplicado { env, console: e.console.clone(), ini, chave_cache: chave_cache(e) })
}

// ---- settings.ini do larp -------------------------------------------------------------------------------------
// Mesmo formato do larp (crates/larp-hle/src/settings/file.rs): linhas `chave = valor` em `[seções]`, comentários com
// `;` ou `#`. Trocamos só a linha da chave e deixamos todas as outras, comentários e ordem como estão.

fn chave_da_linha(linha: &str) -> Option<&str> {
    let t = linha.trim();
    if t.is_empty() || t.starts_with([';', '#', '[']) {
        return None;
    }
    Some(t.split_once('=')?.0.trim())
}

fn valor_da_linha(linha: &str) -> Option<&str> {
    let t = linha.trim();
    let (_, v) = t.split_once('=')?;
    Some(v.split([';', '#']).next().unwrap_or("").trim())
}

/// `chave = valor` no lugar da última linha dessa chave; sem ela, no fim da seção `[picture]` (que é criada se faltar).
pub fn ini_definir(texto: &str, chave: &str, valor: &str) -> String {
    let bom = texto.starts_with('\u{FEFF}');
    let corpo = texto.trim_start_matches('\u{FEFF}');
    let crlf = corpo.contains("\r\n");
    let mut linhas: Vec<String> = corpo.lines().map(str::to_owned).collect();
    let nova = format!("{chave} = {valor}");
    if let Some(i) = linhas.iter().rposition(|l| chave_da_linha(l) == Some(chave)) {
        linhas[i] = nova;
    } else if let Some(ini) = linhas.iter().position(|l| l.trim() == "[picture]") {
        let fim = linhas[ini + 1..].iter().position(|l| l.trim().starts_with('[')).map_or(linhas.len(), |n| ini + 1 + n);
        let depois = (ini + 1..fim).rev().find(|&i| chave_da_linha(&linhas[i]).is_some()).unwrap_or(ini);
        linhas.insert(depois + 1, nova);
    } else {
        if linhas.last().is_some_and(|l| !l.trim().is_empty()) {
            linhas.push(String::new());
        }
        linhas.push("[picture]".into());
        linhas.push(nova);
    }
    let nl = if crlf { "\r\n" } else { "\n" };
    let mut saida = linhas.join(nl);
    saida.push_str(nl);
    if bom {
        saida.insert(0, '\u{FEFF}');
    }
    saida
}

/// O valor atual de uma chave no texto do arquivo (a última linha vale, como no larp).
pub fn ini_valor(texto: &str, chave: &str) -> Option<String> {
    texto.trim_start_matches('\u{FEFF}').lines().rev().find(|l| chave_da_linha(l) == Some(chave)).and_then(valor_da_linha).map(str::to_string)
}

/// A pasta do título dentro de `saves`: o larp guarda tudo em `<saves>\<TitleId em 8 dígitos hexa>\`.
/// Procura a que já existe (o jogo já abriu uma vez); `None` se ainda não há.
pub fn pasta_do_titulo(saves: &Path) -> Option<std::path::PathBuf> {
    let mut achadas: Vec<_> = std::fs::read_dir(saves)
        .ok()?
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter(|e| {
            let n = e.file_name().to_string_lossy().to_string();
            n.len() == 8 && n.chars().all(|c| c.is_ascii_hexdigit())
        })
        .map(|e| e.path())
        .collect();
    achadas.sort();
    // com mais de uma, vale a que já tem o settings.ini do larp; senão a primeira
    achadas.iter().find(|p| p.join("settings.ini").is_file()).or(achadas.first()).cloned()
}

/// O TitleId do `MicrosoftGame.config` que fica ao lado do exe do jogo, como o larp o lê
/// (`Game/TitleId`, hexa) e o usa no nome da pasta: 8 dígitos hexa em maiúsculas.
pub fn titulo_do_manifesto(texto: &str) -> Option<String> {
    let ini = texto.find("<TitleId>")? + "<TitleId>".len();
    let fim = texto[ini..].find("</TitleId>")? + ini;
    let v = texto[ini..fim].trim();
    let v = v.strip_prefix("0x").or_else(|| v.strip_prefix("0X")).unwrap_or(v);
    u32::from_str_radix(v, 16).ok().map(|n| format!("{n:08X}"))
}

/// A pasta do título: a que já existe em `saves` ou, na primeira vez (o jogo nunca abriu), a que o manifesto ao lado
/// do exe do jogo manda criar. `None` se não der para saber (a geração de quadros fica no padrão do larp, desligada).
pub fn pasta_do_titulo_ou_nova(saves: &Path, jogo_exe: &Path) -> Option<std::path::PathBuf> {
    if let Some(p) = pasta_do_titulo(saves) {
        return Some(p);
    }
    let manifesto = std::fs::read_to_string(jogo_exe.parent()?.join("MicrosoftGame.config")).ok()?;
    let pasta = saves.join(titulo_do_manifesto(&manifesto)?);
    std::fs::create_dir_all(&pasta).ok()?;
    Some(pasta)
}

/// Grava as linhas do Personalizado no `settings.ini` da pasta do título e devolve o que foi escrito (para
/// `desfazer_ini`). Só toca nas chaves nossas; só reescreve o arquivo se algo mudou.
pub fn gravar_ini(pasta: &Path, pares: &[(&'static str, String)]) -> Res<Vec<(String, String)>> {
    let arq = pasta.join("settings.ini");
    let mut texto = std::fs::read_to_string(&arq).unwrap_or_default();
    let original = texto.clone();
    for (k, v) in pares {
        texto = ini_definir(&texto, k, v);
    }
    if texto != original {
        let novo = pasta.join("settings.ini.new");
        std::fs::write(&novo, &texto)?;
        std::fs::rename(&novo, &arq)?;
    }
    Ok(pares.iter().map(|(k, v)| ((*k).to_string(), v.clone())).collect())
}

/// Volta ao `default` o que o Personalizado escreveu e a pessoa não mexeu depois (Fiel e Leve nunca herdam uma
/// geração de quadros do Personalizado). O que ela mudou no jogo (F11) depois da nossa escrita fica como está.
pub fn desfazer_ini(pasta: &Path, escritos: &[(String, String)]) -> Res<()> {
    let arq = pasta.join("settings.ini");
    let Ok(original) = std::fs::read_to_string(&arq) else { return Ok(()) };
    let mut texto = original.clone();
    for (k, v) in escritos {
        if ini_valor(&texto, k).as_deref() == Some(v.as_str()) {
            texto = ini_definir(&texto, k, "default");
        }
    }
    if texto != original {
        let novo = pasta.join("settings.ini.new");
        std::fs::write(&novo, &texto)?;
        std::fs::rename(&novo, &arq)?;
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    fn perfis() -> Perfis {
        Perfis::de_texto(include_str!("../../dados/perfis.json")).unwrap()
    }
    fn amd() -> Hardware {
        Hardware { fabricante: AMD, nome: "AMD Radeon RX 7800 XT".into(), fsr4: true, extras: true, ..Default::default() }
    }
    fn rtx(nome: &str, arquivos: bool) -> Hardware {
        Hardware { fabricante: NVIDIA, nome: format!("NVIDIA GeForce {nome}"), fsr4: false, integrada: false, sem_rt: false, dlss_upscaler: arquivos, dlss_fg: arquivos, vram_mb: 0, extras: true }
    }
    fn linha<'a>(p: &'a Painel, id: &str) -> &'a Linha {
        p.linhas.iter().find(|l| l.id == id).unwrap()
    }
    fn opcao<'a>(p: &'a Painel, l: &str, o: &str) -> &'a Opcao {
        linha(p, l).opcoes.iter().find(|x| x.id == o).unwrap()
    }

    #[test]
    fn serie_da_rtx_pelo_nome() {
        let s = |n: &str| rtx(n, false).serie_rtx();
        assert_eq!((s("RTX 2060"), s("RTX 3050 Ti Laptop GPU"), s("RTX 4070 Ti"), s("RTX 5090")), (Some(20), Some(30), Some(40), Some(50)));
        assert_eq!(s("GTX 1660"), None);
        assert_eq!(amd().serie_rtx(), None);
        assert!(rtx("RTX 4060", false).aceita_desbloqueio() && rtx("RTX 5070", false).aceita_desbloqueio());
        assert!(!rtx("RTX 3080", false).aceita_desbloqueio() && !rtx("RTX 2080", false).aceita_desbloqueio());
    }

    #[test]
    fn tudo_no_automatico_so_tira_o_gerador_do_ambiente() {
        let p = perfis();
        for base in PARTIR_DE {
            let a = aplicar(&p, &amd(), &Escolhas::padrao(base)).unwrap();
            let mut esperado = p.env_de(base, true).unwrap();
            esperado.remove("LARP_FRAME_GENERATOR");
            assert_eq!(a.env, esperado, "{base}");
            assert_eq!(a.console, "series-s");
            assert_eq!(a.ini, vec![("frame_generation", "off".to_string()), ("frame_generator", "default".to_string())]);
        }
    }

    /// A marca "Automático" na opção que ele usa tem de ser verdade: igual ao ambiente que o launcher monta.
    #[test]
    fn o_automatico_marca_o_que_usa_neste_pc() {
        let p = perfis();
        let intel = Hardware { fabricante: INTEL, nome: "Intel Arc A770".into(), extras: true, ..Default::default() };
        for hw in [amd(), rtx("RTX 4060 Laptop GPU", true), rtx("RTX 4060", false), intel] {
            for base in PARTIR_DE {
                let e = Escolhas::padrao(base);
                let env = p.env_de(base, true).unwrap();
                let t = painel(&hw, &e);
                let usa = |id: &str| t.linhas.iter().find(|l| l.id == id).and_then(|l| l.usa);
                assert_eq!(usa("fps"), env.get("LARP_FRAME_RATE").map(String::as_str), "{base}");
                assert_eq!(usa("upscaler"), Some(crate::padroes::padrao(&hw).upscaler), "{}", hw.nome);
                assert_eq!(usa("resolucao"), None);
                // toda marca aponta para uma opção que existe, pode ser escolhida e não é o próprio automático
                for l in t.linhas.iter().filter(|l| l.visivel) {
                    if let Some(u) = l.usa {
                        assert!(u != "auto" && l.opcoes.iter().any(|o| o.id == u && o.ok), "{} {} {u}", hw.nome, l.id);
                    }
                }
            }
        }
        let usa = |hw: &Hardware, fg: &str, id: &str| {
            let mut e = Escolhas::padrao("leve");
            e.fg = fg.into();
            painel(hw, &e).linhas.iter().find(|l| l.id == id).and_then(|l| l.usa)
        };
        let nv = rtx("RTX 4060 Laptop GPU", true);
        assert_eq!((usa(&nv, "2x", "upscaler"), usa(&nv, "2x", "gerador"), usa(&nv, "4x", "gerador"), usa(&nv, "2x", "reflex")), (Some("dlss"), Some("dlss"), Some("mvfg"), Some("on")));
        assert_eq!((usa(&amd(), "2x", "gerador"), usa(&amd(), "2x", "antilag2"), usa(&amd(), "2x", "reflex")), (Some("fsr"), Some("off"), None));
    }

    #[test]
    fn geracao_de_quadros_nunca_vai_para_o_ambiente() {
        let p = perfis();
        for fg in FGS {
            for g in ["auto", "mvfg", "fsr"] {
                let mut e = Escolhas::padrao("leve");
                e.fg = fg.into();
                e.gerador = g.into();
                if let Ok(a) = aplicar(&p, &amd(), &e) {
                    assert!(!a.env.contains_key("LARP_FRAME_GENERATION") && !a.env.contains_key("LARP_FRAME_GENERATOR"), "{fg} {g}");
                    assert_eq!(a.ini[0], ("frame_generation", fg.to_string()));
                }
            }
        }
    }

    #[test]
    fn de_3x_a_6x_em_qualquer_placa_e_mvfg() {
        let p = perfis();
        for hw in [amd(), rtx("RTX 3060", true), Hardware { fabricante: INTEL, nome: "Intel Arc A770".into(), extras: true, ..Default::default() }] {
            for fg in ["3x", "4x", "5x", "6x"] {
                let mut e = Escolhas::padrao("fiel");
                e.fg = fg.into();
                let a = aplicar(&p, &hw, &e).unwrap();
                assert_eq!(a.ini[1], ("frame_generator", "mvfg".to_string()), "{} {fg}", hw.nome);
            }
        }
        // 2x no automático: o larp escolhe (DLSS onde gera, senão FSR)
        let mut e = Escolhas::padrao("fiel");
        e.fg = "2x".into();
        assert_eq!(aplicar(&p, &amd(), &e).unwrap().ini[1].1, "default");
    }

    #[test]
    fn fsr_faz_so_2x_e_fg_exige_upscaler() {
        let hw = amd();
        let mut e = Escolhas::padrao("leve");
        e.fg = "3x".into();
        e.gerador = "fsr".into();
        assert_eq!(problema(&hw, &e), Some("pers.motivo.fsr_so_2x"));
        assert!(aplicar(&perfis(), &hw, &e).is_err());
        let mut e = Escolhas::padrao("leve");
        e.upscaler = "off".into();
        e.fg = "2x".into();
        assert_eq!(problema(&hw, &e), Some("pers.motivo.precisa_upscaler"));
        // a tela apaga as duas pontas do conflito, com motivo
        let mut e = Escolhas::padrao("leve");
        e.fg = "2x".into();
        let p = painel(&hw, &e);
        assert_eq!(opcao(&p, "upscaler", "off").motivo, Some("pers.motivo.desligue_fg"));
        let mut e = Escolhas::padrao("leve");
        e.upscaler = "off".into();
        let p = painel(&hw, &e);
        assert_eq!(opcao(&p, "fg", "4x").motivo, Some("pers.motivo.precisa_upscaler"));
        assert!(opcao(&p, "fg", "off").ok);
    }

    #[test]
    fn dlss_apagado_com_motivo_sem_os_arquivos_da_nvidia() {
        let sem = painel(&rtx("RTX 4070", false), &Escolhas::padrao("leve"));
        assert_eq!(opcao(&sem, "upscaler", "dlss").motivo, Some("pers.motivo.sem_arquivos_nvidia"));
        assert_eq!(opcao(&sem, "gerador", "dlss").motivo, Some("pers.motivo.sem_arquivos_nvidia"));
        let com = painel(&rtx("RTX 4070", true), &Escolhas::padrao("leve"));
        assert!(opcao(&com, "upscaler", "dlss").ok && opcao(&com, "upscaler", "dlss").selo == Some("experimental"));
        // fora da NVIDIA o motivo é outro
        let amd = painel(&amd(), &Escolhas::padrao("leve"));
        assert_eq!(opcao(&amd, "upscaler", "dlss").motivo, Some("pers.motivo.so_nvidia_rtx"));
        let mut e = Escolhas::padrao("leve");
        e.upscaler = "dlss".into();
        assert_eq!(problema(&rtx("RTX 4070", false), &e), Some("pers.motivo.sem_arquivos_nvidia"));
        assert_eq!(problema(&rtx("RTX 4070", true), &e), None);
    }

    #[test]
    fn desbloqueio_so_aparece_na_rtx_40_e_50_e_usa_so_o_embutido() {
        for (n, aparece) in [("RTX 2060", false), ("RTX 3080", false), ("RTX 4060", true), ("RTX 5080", true)] {
            assert_eq!(linha(&painel(&rtx(n, true), &Escolhas::padrao("leve")), "mfg").visivel, aparece, "{n}");
        }
        assert!(!linha(&painel(&amd(), &Escolhas::padrao("leve")), "mfg").visivel);
        let hw = rtx("RTX 4070", true);
        let mut e = Escolhas::padrao("leve");
        e.mfg = true;
        let a = aplicar(&perfis(), &hw, &e).unwrap();
        assert_eq!(a.env["LARP_MFG_UNLOCKER"], "1");
        assert!(!a.env.keys().any(|k| k.contains("MFG_UNLOCKER_DLL") || k.contains("STREAMLINE") || k.contains("FG_BACKEND")), "só o embutido");
        // RTX 30 não pode ligar (a nossa documentação diz RTX 40 e 50)
        assert_eq!(problema(&rtx("RTX 3080", true), &e), Some("pers.motivo.so_rtx_40_50"));
        // sem os arquivos da NVIDIA a linha aparece, mas o "ligado" fica apagado
        let sem = painel(&rtx("RTX 4070", false), &Escolhas::padrao("leve"));
        assert_eq!(opcao(&sem, "mfg", "on").motivo, Some("pers.motivo.sem_arquivos_nvidia"));
    }

    #[test]
    fn dlss_de_3x_a_6x_so_com_desbloqueio() {
        let hw = rtx("RTX 4070", true);
        let mut e = Escolhas::padrao("leve");
        e.fg = "4x".into();
        e.gerador = "dlss".into();
        assert_eq!(problema(&hw, &e), Some("pers.motivo.dlss_precisa_desbloqueio"));
        e.mfg = true;
        assert_eq!(problema(&hw, &e), None);
        assert_eq!(aplicar(&perfis(), &hw, &e).unwrap().ini[1].1, "dlss");
    }

    #[test]
    fn reflex_so_nvidia_antilag_so_amd() {
        let p = painel(&amd(), &Escolhas::padrao("leve"));
        assert!(linha(&p, "antilag2").visivel && !linha(&p, "reflex").visivel);
        assert_eq!(opcao(&p, "reflex", "boost").motivo, Some("pers.motivo.so_nvidia"));
        let p = painel(&rtx("RTX 4070", true), &Escolhas::padrao("leve"));
        assert!(linha(&p, "reflex").visivel && !linha(&p, "antilag2").visivel);
        assert_eq!(opcao(&p, "antilag2", "on").motivo, Some("pers.motivo.so_amd"));
        let mut e = Escolhas::padrao("leve");
        e.reflex = "boost".into();
        e.antilag2 = "on".into();
        assert!(problema(&amd(), &e).is_some());
        let a = aplicar(&perfis(), &rtx("RTX 4070", true), &Escolhas { antilag2: "auto".into(), ..e }).unwrap();
        assert_eq!(a.env["LARP_REFLEX"], "boost");
    }

    #[test]
    fn selos_experimentais() {
        let hw = rtx("RTX 4070", true);
        let mut e = Escolhas::padrao("leve");
        e.rt = false;
        e.fg = "3x".into();
        let p = painel(&hw, &e);
        assert_eq!(opcao(&p, "rt", "off").selo, Some("experimental"));
        assert_eq!(opcao(&p, "rt", "on").selo, None);
        assert_eq!(opcao(&p, "fg", "3x").selo, Some("experimental"));
        assert_eq!(opcao(&p, "fg", "2x").selo, None);
        assert_eq!(opcao(&p, "gerador", "mvfg").selo, Some("experimental"));
        assert_eq!(opcao(&p, "upscaler", "dlss").selo, Some("experimental"));
        assert!(p.pouco_testada);
        assert!(!painel(&amd(), &Escolhas::padrao("leve")).pouco_testada);
        assert!(p.avisos.contains(&"pers.aviso.fg_base_baixa"));
    }

    #[test]
    fn rt_desligado_e_lite_nunca_off() {
        let mut e = Escolhas::padrao("fiel");
        e.rt = false;
        let a = aplicar(&perfis(), &amd(), &e).unwrap();
        assert_eq!(a.env["LARP_RAY_TRACING"], "lite");
        assert!(!a.env.values().any(|v| v.to_ascii_lowercase().contains("ray_tracing=off")));
        let ligado = aplicar(&perfis(), &amd(), &Escolhas::padrao("fiel")).unwrap();
        assert!(!ligado.env.contains_key("LARP_RAY_TRACING"));
    }

    #[test]
    fn mapeia_resolucao_qualidade_fps_e_console() {
        let mut e = Escolhas::padrao("leve");
        e.resolucao = "1440p".into();
        e.qualidade = "ultra_qualidade".into();
        e.fps = "50".into();
        e.console = "series-x".into();
        e.upscaler = "fsr3".into();
        let a = aplicar(&perfis(), &amd(), &e).unwrap();
        assert_eq!((a.env["LARP_RESOLUTION"].as_str(), a.env["LARP_UPSCALER_SCALE"].as_str(), a.env["LARP_FRAME_RATE"].as_str()), ("2560x1440", "ultra quality", "50"));
        assert_eq!((a.env["LARP_UPSCALER"].as_str(), a.env["LARP_FSR_VERSION"].as_str()), ("fsr", "3"));
        assert_eq!(a.console, "series-x");
        // automático não mexe no que a base já tem
        let b = aplicar(&perfis(), &amd(), &Escolhas::padrao("leve")).unwrap();
        assert_eq!(b.env["LARP_FRAME_RATE"], "30");
        assert_eq!(b.env["LARP_UPSCALER_SCALE"], "quality");
    }

    #[test]
    fn so_o_que_muda_shaders_pede_novo_preparo() {
        let base = Escolhas::padrao("leve");
        assert!(!refaz_shaders(&base));
        let mexem: [fn(&mut Escolhas); 3] = [|e| e.resolucao = "4k".into(), |e| e.rt = false, |e| e.console = "series-x".into()];
        for mexe in mexem {
            let mut e = base.clone();
            mexe(&mut e);
            assert!(refaz_shaders(&e));
            assert_ne!(chave_cache(&e), chave_cache(&base));
        }
        let livres: [fn(&mut Escolhas); 5] = [|e| e.upscaler = "fsr3".into(), |e| e.qualidade = "desempenho".into(), |e| e.fps = "60".into(), |e| e.fg = "4x".into(), |e| e.reflex = "on".into()];
        for livre in livres {
            let mut e = base.clone();
            livre(&mut e);
            assert!(!refaz_shaders(&e));
            assert_eq!(chave_cache(&e), chave_cache(&base));
        }
    }

    #[test]
    fn normalizar_conserta_o_que_nao_vale_mais() {
        // o arquivo da NVIDIA sumiu, ou a pessoa trocou de placa: volta ao automático em vez de quebrar o jogo
        let mut e = Escolhas::padrao("leve");
        e.upscaler = "dlss".into();
        e.fg = "4x".into();
        e.gerador = "dlss".into();
        e.mfg = true;
        e.reflex = "boost".into();
        let n = normalizar(&amd(), &e);
        assert_eq!(problema(&amd(), &n), None);
        assert_eq!((n.upscaler.as_str(), n.gerador.as_str(), n.reflex.as_str(), n.mfg), ("auto", "auto", "auto", false));
        assert_eq!(n.fg, "4x", "a geração de quadros fica; o gerador cai para o automático (MVFG)");
        let mut lixo = Escolhas::padrao("leve");
        lixo.resolucao = "8k".into();
        lixo.partir_de = "media".into();
        let n = normalizar(&amd(), &lixo);
        assert_eq!((n.resolucao.as_str(), n.partir_de.as_str()), ("auto", "leve"));
        // nunca devolve algo que ainda seja recusado, para qualquer combinação das listas
        let hws = [amd(), rtx("RTX 3060", false), rtx("RTX 5070", true), Hardware::default()];
        for hw in &hws {
            for up in UPSCALERS {
                for fg in FGS {
                    for g in GERADORES {
                        for mfg in [false, true] {
                            let e = Escolhas { upscaler: up.into(), fg: fg.into(), gerador: g.into(), mfg, reflex: "on".into(), antilag2: "on".into(), ..Escolhas::padrao("fiel") };
                            assert_eq!(problema(hw, &normalizar(hw, &e)), None, "{} {up} {fg} {g} {mfg}", hw.nome);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn variaveis_passam_na_validacao_dos_perfis() {
        // nenhuma chave nova pode quebrar as regras de `Perfis::validar` (nomes, tamanho, sem caminho, sem RT off)
        let mut e = Escolhas::padrao("fiel");
        e.resolucao = "5120x1440".into();
        e.rt = false;
        e.reflex = "boost".into();
        e.mfg = true;
        let a = aplicar(&perfis(), &rtx("RTX 4090", true), &e).unwrap();
        let mut teste = perfis();
        teste.perfis[0].env = a.env.clone();
        teste.validar().unwrap();
    }

    #[test]
    fn ini_troca_so_a_linha_e_guarda_o_resto() {
        let base = "; comentário que fica\r\n[picture]\r\nresolution = default\r\nframe_generation = default ; nota\r\nreflex = on\r\n\r\n[untested]\r\ntaa = 1\r\n";
        let r = ini_definir(base, "frame_generation", "3x");
        assert_eq!(r, "; comentário que fica\r\n[picture]\r\nresolution = default\r\nframe_generation = 3x\r\nreflex = on\r\n\r\n[untested]\r\ntaa = 1\r\n");
        assert_eq!(ini_valor(&r, "frame_generation").as_deref(), Some("3x"));
        // chave que falta entra no fim da sua seção; sem seção nem arquivo, a seção é criada
        let r = ini_definir(base, "frame_generator", "mvfg");
        assert!(r.contains("reflex = on\r\nframe_generator = mvfg\r\n\r\n[untested]"), "{r:?}");
        assert_eq!(ini_definir("", "frame_generation", "2x"), "[picture]\nframe_generation = 2x\n");
        // BOM e LF ficam como estavam
        let r = ini_definir("\u{FEFF}[picture]\nreflex = on\n", "reflex", "boost");
        assert_eq!(r, "\u{FEFF}[picture]\nreflex = boost\n");
        // as outras linhas nunca somem
        for chave in ["frame_generation", "frame_generator", "reflex"] {
            let r = ini_definir(base, chave, "x");
            for l in base.lines().filter(|l| chave_da_linha(l).is_some_and(|k| k != chave) || chave_da_linha(l).is_none()) {
                assert!(r.contains(l), "{chave}: sumiu {l:?}");
            }
        }
    }

    /// As telas de exemplo da interface (`ui/personalizado-exemplos.json`) saem DAQUI, do código de verdade: o modo
    /// de demonstração e os testes de tela usam este arquivo, então ele não pode ficar velho. Para regerar:
    /// `VBLANK_GERAR_EXEMPLOS=1 cargo test -p vblank-core exemplos_da_interface`.
    #[test]
    fn exemplos_da_interface_batem_com_o_codigo() {
        let intel = Hardware { fabricante: INTEL, nome: "Intel Arc A770".into(), extras: true, ..Default::default() };
        let mut x = Escolhas::padrao("fiel");
        x.fg = "4x".into();
        x.rt = false;
        x.console = "series-x".into();
        x.resolucao = "1440p".into();
        let mut dlss = Escolhas::padrao("leve");
        dlss.upscaler = "dlss".into();
        dlss.fg = "5x".into();
        dlss.gerador = "dlss".into();
        dlss.mfg = true;
        dlss.reflex = "boost".into();
        let casos: Vec<(&str, Painel)> = vec![
            ("amd", painel(&amd(), &Escolhas::padrao("leve"))),
            ("amd_fg_mvfg", painel(&amd(), &x)),
            ("nvidia_com_arquivos", painel(&rtx("RTX 4070", true), &dlss)),
            ("nvidia_sem_arquivos", painel(&rtx("RTX 3060", false), &Escolhas::padrao("fiel"))),
            ("intel", painel(&intel, &Escolhas::padrao("leve"))),
        ];
        let mapa: std::collections::BTreeMap<_, _> = casos.into_iter().collect();
        let gerado = serde_json::to_string_pretty(&mapa).unwrap() + "\n";
        let arq = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../ui/personalizado-exemplos.json");
        if std::env::var_os("VBLANK_GERAR_EXEMPLOS").is_some() {
            std::fs::write(&arq, &gerado).unwrap();
        }
        let atual = std::fs::read_to_string(&arq).unwrap_or_default().replace("\r\n", "\n");
        assert_eq!(atual, gerado, "ui/personalizado-exemplos.json está velho: rode com VBLANK_GERAR_EXEMPLOS=1");
    }

    #[test]
    fn titulo_vem_do_manifesto_na_primeira_vez() {
        assert_eq!(titulo_do_manifesto("<Game><TitleId> 4a2b0c1d </TitleId></Game>").as_deref(), Some("4A2B0C1D"));
        assert_eq!(titulo_do_manifesto("<TitleId>0x1F</TitleId>").as_deref(), Some("0000001F"));
        assert_eq!(titulo_do_manifesto("<TitleId>zzz</TitleId>"), None);
        assert_eq!(titulo_do_manifesto("sem nada"), None);
        let t = std::env::temp_dir().join(format!("vblank-pers-t-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        let (dump, saves) = (t.join("dump"), t.join("saves"));
        std::fs::create_dir_all(&dump).unwrap();
        std::fs::create_dir_all(&saves).unwrap();
        std::fs::write(dump.join("MicrosoftGame.config"), "<Game><TitleId>4A2B0C1D</TitleId></Game>").unwrap();
        let pasta = pasta_do_titulo_ou_nova(&saves, &dump.join("jogo.exe")).unwrap();
        assert!(pasta.ends_with("4A2B0C1D") && pasta.is_dir());
        // depois disso a pasta existe e vale a que já está lá
        assert_eq!(pasta_do_titulo_ou_nova(&saves, &dump.join("nao-importa.exe")), Some(pasta));
        // sem manifesto e sem pasta: não inventa nada
        assert!(pasta_do_titulo_ou_nova(&t.join("vazio"), &t.join("sem-dump").join("x.exe")).is_none());
        std::fs::remove_dir_all(&t).unwrap();
    }

    #[test]
    fn grava_e_desfaz_sem_apagar_outras_linhas() {
        let t = std::env::temp_dir().join(format!("vblank-pers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        let saves = t.join("saves");
        std::fs::create_dir_all(saves.join("0A1B2C3D")).unwrap();
        std::fs::create_dir_all(saves.join("lixo")).unwrap();
        let pasta = pasta_do_titulo(&saves).unwrap();
        assert!(pasta.ends_with("0A1B2C3D"));
        std::fs::write(pasta.join("settings.ini"), "; meu arquivo\n[picture]\nresolution = 1440p\nframe_generation = default\n").unwrap();
        let pares = vec![("frame_generation", "4x".to_string()), ("frame_generator", "mvfg".to_string())];
        let escritos = gravar_ini(&pasta, &pares).unwrap();
        let txt = std::fs::read_to_string(pasta.join("settings.ini")).unwrap();
        assert_eq!(txt, "; meu arquivo\n[picture]\nresolution = 1440p\nframe_generation = 4x\nframe_generator = mvfg\n");
        // a pessoa mudou o gerador no jogo (F10): o que ela escolheu fica; o que continua nosso volta ao padrão
        std::fs::write(pasta.join("settings.ini"), txt.replace("frame_generator = mvfg", "frame_generator = fsr")).unwrap();
        desfazer_ini(&pasta, &escritos).unwrap();
        let txt = std::fs::read_to_string(pasta.join("settings.ini")).unwrap();
        assert_eq!(txt, "; meu arquivo\n[picture]\nresolution = 1440p\nframe_generation = default\nframe_generator = fsr\n");
        // arquivo que ainda não existe: criado só com as nossas linhas
        let nova = saves.join("0000FFFF");
        std::fs::create_dir_all(&nova).unwrap();
        gravar_ini(&nova, &pares).unwrap();
        assert_eq!(std::fs::read_to_string(nova.join("settings.ini")).unwrap(), "[picture]\nframe_generation = 4x\nframe_generator = mvfg\n");
        // sem pasta de título ainda (o jogo nunca abriu): `None`, e nada é inventado
        assert!(pasta_do_titulo(&t.join("nao-existe")).is_none());
        std::fs::remove_dir_all(&t).unwrap();
    }
}
