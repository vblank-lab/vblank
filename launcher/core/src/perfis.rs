//! Perfis de qualidade = conjuntos de variáveis de ambiente do larp (arquivo `perfis.json`,
//! que vem dentro da build assinada).

use crate::{Erro, Res};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const IDS: [&str; 4] = ["fiel", "leve", "media", "maxima"];

/// Os que já foram validados jogando. Os outros aparecem como "em breve" e o launcher não os abre.
pub const DISPONIVEIS: [&str; 2] = ["fiel", "leve"];

/// O perfil que a pessoa monta (`personalizado.rs`). Não é uma linha do perfis.json: parte de Fiel ou Leve.
pub const PERSONALIZADO: &str = crate::personalizado::ID;

pub fn disponivel(id: &str) -> bool {
    DISPONIVEIS.contains(&id)
}

/// Escolha guardada de uma versão em que Média ou Máxima existiam na tela: vira Leve, sem erro nem aviso.
/// Valor que não é perfil nenhum some (a tela usa a recomendada).
pub fn migrar(id: &str) -> Option<&'static str> {
    if id == PERSONALIZADO {
        return Some(PERSONALIZADO);
    }
    DISPONIVEIS.iter().copied().find(|d| *d == id).or_else(|| IDS.contains(&id).then_some("leve"))
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Lancamento {
    pub exe: String,
    pub args: Vec<String>,
    /// argumentos a mais para placas com pouca memória de vídeo
    #[serde(default)]
    pub pouca_vram: Option<PoucaVram>,
}

/// Entram antes do `--` (o que vem depois dele é do jogo, não do larp).
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PoucaVram {
    pub abaixo_de_mb: u64,
    pub args: Vec<String>,
}

impl Lancamento {
    pub fn args_para(&self, vram_mb: u64) -> Vec<String> {
        let mut v = self.args.clone();
        if let Some(p) = self.pouca_vram.as_ref().filter(|p| vram_mb < p.abaixo_de_mb) {
            let i = v.iter().position(|a| a == "--").unwrap_or(v.len());
            v.splice(i..i, p.args.iter().cloned());
        }
        v
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Perfil {
    pub id: String,
    #[serde(default)]
    pub origem: String,
    pub env: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Perfis {
    pub esquema: u32,
    pub versao: String,
    pub lancamento: Lancamento,
    #[serde(default)]
    pub sem_fsr4: BTreeMap<String, String>,
    pub comum: BTreeMap<String, String>,
    pub perfis: Vec<Perfil>,
    /// A build traz o menu de mods dentro do jogo? Enquanto não trouxer, o launcher não mostra a apresentação dele.
    #[serde(default)]
    pub menu_de_mods: bool,
}

/// Trechos que indicariam ray tracing desligado por inteiro (regra: RT nunca off).
const RT_PROIBIDO: [&str; 6] =
    ["ray_tracing=off", "raytracing=off", "rt_enabled=off", "rt_enabled=0", "rt_global_illumination=off", "global_illumination_quality=off"];

fn chave_ok(k: &str) -> bool {
    (k.starts_with("LARP_") || k.starts_with("GELLHORN_"))
        && k.len() <= 64
        && k.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

impl Perfis {
    pub fn de_texto(t: &str) -> Res<Self> {
        let p: Perfis = serde_json::from_str(t)?;
        p.validar()?;
        Ok(p)
    }

    pub fn validar(&self) -> Res<()> {
        let ruim = |m: String| Err(Erro::novo("perfis", m));
        if self.esquema != 1 {
            return ruim(format!("esquema {}", self.esquema));
        }
        for id in IDS {
            if !self.perfis.iter().any(|p| p.id == id) {
                return ruim(format!("falta o perfil {id}"));
            }
        }
        crate::caminho::relativo_seguro(&self.lancamento.exe)?;
        if !self.lancamento.args.iter().any(|a| a == "{jogo_exe}") {
            return ruim("args sem {jogo_exe}".into());
        }
        let todos = self.comum.iter().chain(self.sem_fsr4.iter()).chain(self.perfis.iter().flat_map(|p| p.env.iter()));
        for (k, v) in todos {
            if !chave_ok(k) || v.len() > 4096 || v.chars().any(|c| c.is_control()) {
                return ruim(format!("variável inválida {k}"));
            }
            if k.contains("PATH") || k.ends_with("_DIR") {
                return ruim(format!("perfil não pode mudar caminhos: {k}"));
            }
            let vl = v.to_ascii_lowercase();
            if let Some(x) = RT_PROIBIDO.iter().find(|x| vl.contains(*x)) {
                return ruim(format!("ray tracing não pode ser desligado inteiro ({x})"));
            }
        }
        Ok(())
    }

    /// Variáveis finais do perfil: comum → perfil → sem FSR 4 (se a placa não tiver) → regras fixas.
    pub fn env_de(&self, id: &str, fsr4: bool) -> Res<BTreeMap<String, String>> {
        let p = self
            .perfis
            .iter()
            .find(|p| p.id == id)
            .ok_or_else(|| Erro::novo("perfis", format!("perfil {id} não existe")))?;
        let mut env = self.comum.clone();
        env.extend(p.env.clone());
        if !fsr4 {
            env.extend(self.sem_fsr4.clone());
        }
        // A geração de quadros NÃO é forçada: com a variável no ambiente o larp trava a linha dela no menu
        // ("fixed_by_env"). Sem a variável e sem settings.ini ela abre desligada (padrão da camada larp:
        // `Target::FrameGeneration => off`, crates/larp-game/src/settings.rs:86) e a pessoa liga no menu do jogo.
        env.remove("LARP_FRAME_GENERATION");
        Ok(env)
    }
}

/// A build instalada em `pasta` tem o menu de mods? (chave `menu_de_mods` do perfis.json dela; sem arquivo ou chave: não)
pub fn menu_na_build(pasta: &std::path::Path) -> bool {
    std::fs::read_to_string(pasta.join("perfis.json")).ok().and_then(|t| Perfis::de_texto(&t).ok()).is_some_and(|p| p.menu_de_mods)
}

/// Recomendação automática (AMD, NVIDIA ou Intel): VRAM em MB, se é integrada e núcleos da CPU.
/// Só recomenda perfil disponível: enquanto Média e Máxima não forem validadas, o mais leve é a Leve.
pub fn recomendar(vram_mb: u64, integrada: bool, nucleos: usize) -> &'static str {
    match (integrada || nucleos < 4, vram_mb) {
        (false, v) if v >= 11 * 1024 + 512 => "fiel", // placas de "12 GB" informam ~11,8 GB
        _ => "leve",
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn personalizado_e_perfil_valido_mas_nao_esta_no_arquivo() {
        assert_eq!(migrar("personalizado"), Some("personalizado"));
        assert!(!IDS.contains(&"personalizado"), "o perfis.json assinado não tem linha para ele");
        assert!(!disponivel("personalizado"), "as listas de Fiel e Leve não mudam");
    }

    #[test]
    fn escolha_de_perfil_escondido_vira_leve() {
        assert_eq!((migrar("fiel"), migrar("leve"), migrar("media"), migrar("maxima"), migrar("xyz")), (Some("fiel"), Some("leve"), Some("leve"), Some("leve"), None));
    }

    #[test]
    fn orcamento_de_texturas_so_com_pouca_vram() {
        let p = Perfis::de_texto(include_str!("../../dados/perfis.json")).unwrap();
        let a = p.lancamento.args_para(8176);
        let (b, sep) = (a.iter().position(|x| x == "--stream-budget").unwrap(), a.iter().position(|x| x == "--").unwrap());
        assert!(b < sep && a[b + 1] == "2500", "{a:?}");
        assert!(!p.lancamento.args_para(16 * 1024).iter().any(|x| x == "--stream-budget"));
    }


    fn reais() -> Perfis {
        Perfis::de_texto(include_str!("../../dados/perfis.json")).expect("perfis.json do repo")
    }

    #[test]
    fn menu_de_mods_so_liga_pela_build() {
        assert!(reais().menu_de_mods, "a build 0.2.0 traz o menu de mods");
        let sem = include_str!("../../dados/perfis.json").replacen("\"menu_de_mods\": true,", "", 1);
        assert!(!Perfis::de_texto(&sem).unwrap().menu_de_mods, "build antiga, sem a chave: sem menu");
        assert!(!menu_na_build(std::path::Path::new("pasta/que/nao/existe")));
    }

    /// O perfis.json que vai para o repositório e para o pacote público nunca leva variável de bancada
    /// (LARP_BENCH_CMD só existe no pacote de teste local) nem o contorno do vidro,
    /// que a V124t/u já corrige dentro do larp.
    #[test]
    fn perfis_publicos_sem_variavel_de_bancada_nem_contorno() {
        let bruto = include_str!("../../dados/perfis.json");
        for proibida in ["LARP_BENCH_CMD", "LARP_AMD_GLASS_PREPASS", "LARP_MEM_LOG", "LARP_GPU_PASS_TIMES", "LARP_HOST_LOG_MS", "cmd.txt", "LARP_FRAME_GENERATION"] {
            assert!(!bruto.contains(proibida), "dados/perfis.json não pode conter {proibida}");
        }
        let p = reais();
        for id in IDS {
            let e = p.env_de(id, true).unwrap();
            assert!(!e.keys().any(|k| k.contains("BENCH") || k == "LARP_AMD_GLASS_PREPASS"), "{id}");
        }
    }

    #[test]
    fn perfis_do_repo_seguem_as_regras() {
        let p = reais();
        for id in IDS {
            let e = p.env_de(id, true).unwrap();
            // contrato: o launcher nunca força a geração de quadros. Com a variável no ambiente o larp trava a linha do
            // menu dele ("fixed_by_env"); sem ela o larp abre desligada (padrão da camada) e a pessoa liga no F11.
            assert!(!e.contains_key("LARP_FRAME_GENERATION"), "{id}: o launcher nunca força a geração de quadros");
            assert_eq!(e["LARP_FSR_VERSION"], "4", "{id}: FSR 4 por padrão");
            assert!(!e.contains_key("LARP_GPU_PASS_TIMES"), "{id}: sem variável de medição");
            let sem = p.env_de(id, false).unwrap();
            assert_eq!(sem["LARP_FSR_VERSION"], "3", "{id}: sem FSR 4 cai para 3");
            // a queda troca só a versão: escala, nitidez e o resto ficam iguais
            let dif: Vec<_> = e.iter().filter(|(k, v)| sem.get(*k) != Some(*v)).map(|(k, _)| k.as_str()).collect();
            assert_eq!(dif, ["LARP_FSR_VERSION"], "{id}");
            assert_eq!(e.len(), sem.len());
        }
        let leve = p.env_de("leve", true).unwrap();
        assert_eq!((leve["LARP_FSR_VERSION"].as_str(), leve["LARP_UPSCALER_SCALE"].as_str(), leve["LARP_SHARPENING"].as_str()), ("4", "quality", "0"));
        let sem = p.env_de("leve", false).unwrap();
        assert_eq!((sem["LARP_FSR_VERSION"].as_str(), sem["LARP_UPSCALER_SCALE"].as_str(), sem["LARP_SHARPENING"].as_str()), ("3", "quality", "0"));
        // os outros continuam como estavam
        assert_eq!(p.env_de("fiel", true).unwrap()["LARP_UPSCALER_SCALE"], "balanced");
        assert_eq!(leve["LARP_DRAW_SCALE"], "0.7");
    }

    #[test]
    fn recusa_rt_desligado_e_caminho() {
        let mut p = reais();
        p.perfis[1].env.insert("LARP_TITLE_SETTINGS".into(), "a=1,ray_tracing=off".into());
        assert!(p.validar().is_err());
        let mut p = reais();
        p.perfis[0].env.insert("LARP_CACHE_DIR".into(), "C:\\x".into());
        assert!(p.validar().is_err());
        let mut p = reais();
        p.perfis[0].env.insert("PATH".into(), "x".into());
        assert!(p.validar().is_err());
    }

    #[test]
    fn recomendacao_por_vram() {
        assert_eq!(recomendar(16 * 1024, false, 8), "fiel");
        assert_eq!(recomendar(12115, false, 8), "fiel"); // RTX 3060 12 GB real
        assert_eq!(recomendar(8176, false, 28), "leve"); // RX 6600M
        assert_eq!(recomendar(6 * 1024, false, 8), "leve");
        assert_eq!(recomendar(4 * 1024, false, 8), "leve");
        assert_eq!(recomendar(16 * 1024, true, 8), "leve");
        assert_eq!(recomendar(12 * 1024, false, 2), "leve"); // CPU de 2 núcleos
        for v in [0, 4, 6, 8, 12, 24] {
            assert!(disponivel(recomendar(v * 1024, false, 8)) && disponivel(recomendar(v * 1024, true, 2)));
        }
        assert!(!disponivel("media") && !disponivel("maxima"));
    }
}
