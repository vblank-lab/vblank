//! O padrão certo para cada placa de vídeo: o launcher olha a placa ao abrir e já deixa escolhido o melhor
//! (Fiel 1:1, Leve e Personalizado). A tabela mora em `dados/hardware.json`, com a razão de cada linha e onde, no
//! código do larp, ela se apoia; aqui só se escolhe a linha e se aplica.
//!
//! Regras:
//! - frame generation começa DESLIGADA em todas (ver `perfis::env_de` e `personalizado::aplicar`);
//! - DLSS só em placa RTX e só quando `nvngx_dlss.dll` está na pasta que o larp procura (`bin\dlss`);
//!   sem o arquivo vai o FSR 3, sem erro e sem travar;
//! - Reflex e Anti-Lag 2 não vão para o ambiente: o larp já abre com o Reflex ligado (`settings.rs:84`) e a variável
//!   travaria a linha do menu F10;
//! - placa que não conhecemos: padrão seguro (FSR 3).

use crate::perfis::Perfis;
use crate::personalizado::Hardware;
use crate::sistema::{AMD, INTEL};
use crate::Res;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::OnceLock;

const TEXTO: &str = include_str!("../../dados/hardware.json");

#[derive(Debug, Clone, Deserialize)]
pub struct Classe {
    pub id: String,
    pub quando: String,
    /// "fsr4", "fsr3" ou "dlss"
    pub upscaler: String,
    /// pode usar o DLSS quando os arquivos da NVIDIA existem
    pub dlss: bool,
    /// o desbloqueio embutido de 3x a 6x existe para esta placa
    pub mfg: bool,
    pub selo: Option<String>,
    pub razao: String,
    pub refs: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Tabela {
    pub classes: Vec<Classe>,
}

pub fn tabela() -> &'static Tabela {
    static T: OnceLock<Tabela> = OnceLock::new();
    T.get_or_init(|| serde_json::from_str(TEXTO).expect("dados/hardware.json inválido"))
}

/// A linha da tabela para esta placa.
pub fn classe_id(hw: &Hardware) -> &'static str {
    match hw.fabricante {
        crate::sistema::NVIDIA => match hw.serie_rtx() {
            Some(50) => "rtx_50",
            Some(40) => "rtx_40",
            Some(_) => "rtx_20_30",
            None if hw.rtx() => "rtx_20_30",
            None => "gtx_sem_rt",
        },
        AMD if hw.fsr4 => "amd_fsr4",
        AMD if hw.integrada => "integrada",
        AMD => "amd_sem_fsr4",
        INTEL if hw.integrada => "integrada",
        INTEL if hw.nome.to_ascii_uppercase().contains("ARC") => "intel_arc",
        _ => "desconhecida",
    }
}

pub fn classe(hw: &Hardware) -> &'static Classe {
    let id = classe_id(hw);
    tabela().classes.iter().find(|c| c.id == id).expect("classe fora da tabela")
}

/// O que fica escolhido para esta placa, já levando em conta os arquivos que existem.
#[derive(Debug, Clone, PartialEq)]
pub struct Padrao {
    pub classe: String,
    /// "fsr4", "fsr3" ou "dlss"
    pub upscaler: &'static str,
    pub selo: Option<String>,
    pub mfg: bool,
}

pub fn padrao(hw: &Hardware) -> Padrao {
    let c = classe(hw);
    let upscaler = match c.upscaler.as_str() {
        "dlss" if c.dlss && hw.rtx() && hw.dlss_upscaler => "dlss",
        "fsr4" if hw.fsr4 => "fsr4",
        _ => "fsr3", // DLSS sem o arquivo, ou o que a tabela pediu mas a placa não tem
    };
    Padrao { classe: c.id.clone(), upscaler, selo: c.selo.clone(), mfg: c.mfg && hw.aceita_desbloqueio() }
}

/// O ambiente do perfil `id` com o padrão da placa por cima. A AMD com FSR 4 fica exatamente como o perfis.json manda.
pub fn env_base(perfis: &Perfis, id: &str, hw: &Hardware) -> Res<BTreeMap<String, String>> {
    let mut env = perfis.env_de(id, hw.fsr4)?;
    ajustar(&mut env, &padrao(hw));
    // o relatório de falhas do driver (DRED) não é de ninguém: o launcher liga só depois de um fechamento com erro
    env.remove("LARP_D3D12_DRED");
    // a página do menu Z-ROX (`LARP_TRAINER`): o nosso mod menu não a usa e `LARP_NO_MODS=1` já vai; nunca é enviada
    env.remove("LARP_TRAINER");
    // "Otimizações do motor": desligada pela pessoa, tira as oito (para separar problema de imagem ou de travada); ligada,
    // as seis LARP_OPT_* vão em toda placa (ligadas por padrão no larp original) e as duas só-AMD ficam só em AMD
    if !hw.extras {
        for v in OTIMIZACOES_MOTOR.iter().chain(OTIMIZACOES_SO_AMD.iter()) {
            env.remove(*v);
        }
    } else if hw.fabricante != AMD {
        for v in OTIMIZACOES_SO_AMD {
            env.remove(v);
        }
    }
    Ok(env)
}

/// As seis `LARP_OPT_*` do larp original (kirksw, PR #424): ligadas por padrão lá, cada uma um opt-in independente
/// (`env_bool_opt_in` por chave; nenhuma exige outra). Vão em toda placa; a chave "Otimizações do motor" desliga todas.
pub const OTIMIZACOES_MOTOR: [&str; 6] = [
    "LARP_OPT_TEX_POOL",
    "LARP_OPT_FAST_VIEWS",
    "LARP_OPT_ASYNC_COPY",
    "LARP_OPT_FAST_BIND",
    "LARP_OPT_ASYNC_RESET",
    "LARP_OPT_FAST_STAND",
];

/// Opt-in até na nossa base e medidas só na RX 6600M: só em AMD (e só com "Otimizações do motor" ligada).
pub const OTIMIZACOES_SO_AMD: [&str; 2] = ["LARP_HEAP_DEDUP", "LARP_COPY_RUNS_ORDERED"];

/// Só o upscaler muda de uma placa para outra (e só o que o padrão manda).
pub fn ajustar(env: &mut BTreeMap<String, String>, p: &Padrao) {
    match p.upscaler {
        "dlss" => {
            env.insert("LARP_UPSCALER".into(), "dlss".into());
        }
        "fsr3" => {
            env.insert("LARP_UPSCALER".into(), "fsr".into());
            env.insert("LARP_FSR_VERSION".into(), "3".into());
        }
        _ => {}
    }
}

/// O perfil que o launcher marca na primeira abertura. Fiel 1:1 (igual ao console, pede placa forte) só em placa
/// claramente acima de uma RTX 3060: 12 GB ou mais de memória de vídeo, fora a integrada, com 4 núcleos ou mais, e
/// ainda RTX 40 ou 50, Radeon com FSR 4, ou 16 GB ou mais (RX 6800/6900, RTX 3090...). RTX 3060 e tudo da mesma
/// classe ou abaixo (RTX 20/30 de até 12 GB, GTX, Arc, Radeon antiga de menos de 16 GB) ficam na Leve.
pub fn recomendar(hw: &Hardware, vram_mb: u64, nucleos: usize) -> &'static str {
    let c = classe_id(hw);
    let forte = (matches!(c, "rtx_40" | "rtx_50" | "amd_fsr4") && vram_mb >= 11 * 1024 + 512) // placas de "12 GB" informam ~11,8 GB
        || (vram_mb >= 15 * 1024 + 512 && !matches!(c, "integrada" | "desconhecida"));
    if forte && !hw.integrada && nucleos >= 4 { "fiel" } else { "leve" }
}

/// O que a tela mostra: "Detectamos: <placa> · <processador>. Já deixamos o melhor para o seu PC."
#[derive(Debug, Clone, serde::Serialize, PartialEq)]
pub struct Detectado {
    pub placa: String,
    pub processador: String,
    pub classe: String,
    /// "fsr4", "fsr3" ou "dlss": o que o "automático" faz nesta placa
    pub upscaler: &'static str,
    /// placa que ainda não tivemos para testar (NVIDIA, Intel Arc, a que não conhecemos)
    pub selo_placa: bool,
    /// processador que ainda não tivemos para testar (AMD Ryzen; o Intel está provado no PC de testes)
    pub selo_cpu: bool,
    /// quantas outras placas o jogo poderia usar (notebook com integrada e dedicada)
    pub outras: usize,
    /// a placa é outra desde a última vez que o launcher abriu
    pub trocou: bool,
    /// ... e escolhas manuais que não valem na placa nova voltaram ao automático
    pub escolhas_voltaram: bool,
}

/// Placas de classes ainda não testadas que já passaram pelos nossos PCs (as mesmas de `ui/testados.json`).
pub fn ja_testamos(placa: &str) -> bool {
    placa.contains("RTX 4060 Laptop")
}

/// `vista`: a placa da última vez (`None`: primeira vez); `atual`: a placa de agora, no mesmo formato.
pub fn detectado(hw: &Hardware, cpu: &crate::sistema::Cpu, outras: usize, vista: Option<&str>, atual: &str) -> Detectado {
    let p = padrao(hw);
    Detectado {
        placa: hw.nome.clone(),
        processador: cpu.nome.clone(),
        classe: p.classe,
        upscaler: p.upscaler,
        selo_placa: p.selo.as_deref() == Some("nao_testado") && !ja_testamos(&hw.nome),
        selo_cpu: cpu.fabricante == "amd",
        outras,
        trocou: vista.is_some_and(|v| v != atual),
        escolhas_voltaram: false,
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn hw(fab: u32, nome: &str, fsr4: bool, integrada: bool, dlss: bool) -> Hardware {
        Hardware { fabricante: fab, nome: nome.into(), fsr4, integrada, sem_rt: false, dlss_upscaler: dlss, dlss_fg: dlss, vram_mb: 0, extras: true }
    }

    #[test]
    fn a_tabela_tem_todas_as_linhas_com_razao_e_referencia() {
        let ids: Vec<_> = tabela().classes.iter().map(|c| c.id.as_str()).collect();
        for esperado in ["amd_fsr4", "amd_sem_fsr4", "rtx_20_30", "rtx_40", "rtx_50", "gtx_sem_rt", "intel_arc", "integrada", "desconhecida"] {
            assert!(ids.contains(&esperado), "falta {esperado}");
        }
        for c in &tabela().classes {
            assert!(!c.razao.is_empty() && !c.quando.is_empty() && !c.refs.is_empty(), "{} sem razão ou referência", c.id);
            assert!(c.refs.iter().all(|r| r.contains(':') || r.contains(' ')), "{:?}", c.refs);
            assert!(["fsr4", "fsr3", "dlss"].contains(&c.upscaler.as_str()));
            assert_eq!(c.dlss, c.upscaler == "dlss", "{}", c.id);
            // nunca prometemos teste de placa que não tivemos
            if matches!(c.id.as_str(), "rtx_20_30" | "rtx_40" | "rtx_50" | "gtx_sem_rt" | "intel_arc" | "desconhecida") {
                assert_eq!(c.selo.as_deref(), Some("nao_testado"), "{}", c.id);
            }
        }
        assert!(!TEXTO.to_lowercase().contains("testada por nós"), "o texto nunca diz que testamos");
    }

    #[test]
    fn cada_placa_cai_na_linha_certa() {
        let casos = [
            (crate::sistema::NVIDIA, "NVIDIA GeForce RTX 3060", false, false, "rtx_20_30"),
            (crate::sistema::NVIDIA, "NVIDIA GeForce RTX 2070 SUPER", false, false, "rtx_20_30"),
            (crate::sistema::NVIDIA, "NVIDIA GeForce RTX 4060", false, false, "rtx_40"),
            (crate::sistema::NVIDIA, "NVIDIA GeForce RTX 4070 Laptop GPU", false, false, "rtx_40"),
            (crate::sistema::NVIDIA, "NVIDIA GeForce RTX 5070", false, false, "rtx_50"),
            (crate::sistema::NVIDIA, "NVIDIA RTX 5000 Ada Generation", false, false, "rtx_40"),
            (crate::sistema::NVIDIA, "NVIDIA RTX PRO 6000 Blackwell", false, false, "rtx_50"),
            (crate::sistema::NVIDIA, "NVIDIA RTX A4000", false, false, "rtx_20_30"),
            (crate::sistema::NVIDIA, "NVIDIA GeForce GTX 1060 6GB", false, false, "gtx_sem_rt"),
            (AMD, "AMD Radeon RX 580 Series", false, false, "amd_sem_fsr4"),
            (AMD, "AMD Radeon RX 6600M", true, false, "amd_fsr4"),
            (AMD, "AMD Radeon RX 7900 XTX", true, false, "amd_fsr4"),
            (AMD, "AMD Radeon RX 9070", true, false, "amd_fsr4"),
            (AMD, "AMD Radeon(TM) Vega 8 Graphics", false, true, "integrada"),
            (AMD, "AMD Radeon 780M Graphics", true, true, "amd_fsr4"),
            (INTEL, "Intel(R) Arc(TM) B580 Graphics", false, false, "intel_arc"),
            (INTEL, "Intel(R) Arc(TM) A770 Graphics", false, false, "intel_arc"),
            (INTEL, "Intel(R) Iris(R) Xe Graphics", false, true, "integrada"),
            (INTEL, "Intel(R) UHD Graphics 630", false, true, "integrada"),
            (INTEL, "Intel(R) Arc(TM) Graphics", false, true, "integrada"),
            (0, "", false, false, "desconhecida"),
            (0x1234, "Placa Misteriosa", false, false, "desconhecida"),
        ];
        for (fab, nome, fsr4, integ, quer) in casos {
            assert_eq!(classe_id(&hw(fab, nome, fsr4, integ, true)), quer, "{nome}");
        }
    }

    #[test]
    fn dlss_so_com_o_arquivo_senao_fsr3() {
        for nome in ["NVIDIA GeForce RTX 3060", "NVIDIA GeForce RTX 4060", "NVIDIA GeForce RTX 5070"] {
            assert_eq!(padrao(&hw(crate::sistema::NVIDIA, nome, false, false, true)).upscaler, "dlss", "{nome}");
            assert_eq!(padrao(&hw(crate::sistema::NVIDIA, nome, false, false, false)).upscaler, "fsr3", "{nome} sem arquivo");
        }
        assert_eq!(padrao(&hw(crate::sistema::NVIDIA, "NVIDIA GeForce GTX 1060", false, false, true)).upscaler, "fsr3", "GTX nunca usa DLSS");
        assert_eq!(padrao(&hw(AMD, "AMD Radeon RX 7900 XTX", true, false, true)).upscaler, "fsr4");
        assert_eq!(padrao(&hw(AMD, "AMD Radeon RX 580", false, false, true)).upscaler, "fsr3");
        assert_eq!(padrao(&hw(INTEL, "Intel(R) Arc(TM) B580", false, false, true)).upscaler, "fsr3");
    }

    #[test]
    fn detectado_diz_placa_processador_selo_e_troca() {
        let amd = hw(AMD, "AMD Radeon RX 7900 XTX", true, false, false);
        let cpu = |f: &str| crate::sistema::Cpu { nome: "x".into(), fabricante: f.into() };
        let d = detectado(&amd, &cpu("intel"), 0, Some("1002:744C"), "1002:744C");
        assert!(!d.selo_placa && !d.selo_cpu && !d.trocou && d.upscaler == "fsr4");
        let d = detectado(&amd, &cpu("amd"), 0, Some("10DE:2504"), "1002:744C");
        assert!(d.selo_cpu && d.trocou, "Ryzen leva o selo e a placa trocada é percebida");
        let rtx = hw(crate::sistema::NVIDIA, "NVIDIA GeForce RTX 4060", false, false, true);
        assert!(detectado(&rtx, &cpu("intel"), 1, None, "10DE:2882").selo_placa, "NVIDIA leva o selo");
        let nossa = hw(crate::sistema::NVIDIA, "NVIDIA GeForce RTX 4060 Laptop GPU", false, false, true);
        assert!(!detectado(&nossa, &cpu("intel"), 1, None, "x").selo_placa, "a do nosso notebook de teste não leva");
        assert!(detectado(&rtx, &cpu("intel"), 1, None, "10DE:2882").outras == 1 && !detectado(&rtx, &cpu("intel"), 1, None, "x").trocou);
        assert!(detectado(&hw(INTEL, "Intel(R) Arc(TM) B580", false, false, false), &cpu("intel"), 0, None, "").selo_placa);
    }

    #[test]
    fn desbloqueio_so_na_rtx_40_e_50() {
        let m = |n: &str| padrao(&hw(crate::sistema::NVIDIA, n, false, false, true)).mfg;
        assert!(!m("NVIDIA GeForce RTX 3060") && m("NVIDIA GeForce RTX 4060") && m("NVIDIA GeForce RTX 5070") && !m("NVIDIA GeForce GTX 1060"));
    }

    #[test]
    fn fiel_so_em_placa_acima_da_rtx_3060() {
        use crate::sistema::{AMD, INTEL, NVIDIA};
        let hw = |fab, nome: &str| Hardware { fabricante: fab, nome: nome.into(), fsr4: crate::sistema::fsr4_disponivel(fab, nome), integrada: false, sem_rt: false, dlss_upscaler: true, dlss_fg: true, vram_mb: 0, extras: true };
        let r = |fab, nome: &str, gb: f64| recomendar(&hw(fab, nome), (gb * 1024.0) as u64 - 200, 8);
        for (fab, nome, gb, quer) in [
            (NVIDIA, "NVIDIA GeForce RTX 3060", 12.0, "leve"), (NVIDIA, "NVIDIA GeForce RTX 3080 Ti", 12.0, "leve"), (NVIDIA, "NVIDIA GeForce RTX 3070", 8.0, "leve"),
            (NVIDIA, "NVIDIA GeForce GTX 1080 Ti", 11.0, "leve"), (NVIDIA, "NVIDIA GeForce RTX 4060", 8.0, "leve"), (NVIDIA, "NVIDIA GeForce RTX 4070", 12.0, "fiel"),
            (NVIDIA, "NVIDIA GeForce RTX 5070", 12.0, "fiel"), (NVIDIA, "NVIDIA GeForce RTX 3090", 24.0, "fiel"), (AMD, "AMD Radeon RX 6600M", 8.0, "leve"),
            (AMD, "AMD Radeon RX 6800 XT", 16.0, "fiel"), (AMD, "AMD Radeon RX 7900 XTX", 24.0, "fiel"), (AMD, "AMD Radeon RX 9070", 16.0, "fiel"),
            (INTEL, "Intel(R) Arc(TM) B580 Graphics", 12.0, "leve"), (INTEL, "Intel(R) Arc(TM) A770 Graphics", 16.0, "fiel"),
        ] {
            assert_eq!(r(fab, nome, gb), quer, "{nome} {gb} GB");
        }
        assert_eq!(recomendar(&hw(NVIDIA, "NVIDIA GeForce RTX 4090"), 24 * 1024, 2), "leve", "CPU de 2 núcleos");
    }
}
