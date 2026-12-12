//! Quanto espaço o jogo precisa além do dump, e em que disco: a pasta do vblank.lab é onde a pessoa escolheu, mas
//! o driver guarda os shaders dele no perfil do Windows, quase sempre no C:.

use std::path::Path;

// Os números ficam todos aqui. Valores provisórios (12/12/2026), com folga sobre o maior já medido; a trocar pelos
// de uma instalação do zero.
/// pasta do vblank.lab: build, cache do larp (até 6,5 GB medidos), saves e logs
pub const PASTA_GB: u64 = 10;
/// cache do driver de vídeo (13,8 GB medidos numa AMD, somando várias builds)
pub const DRIVER_GB: u64 = 20;
/// com os shaders já preparados, os caches já estão no disco: só uma folga para crescer
pub const PREPARADO_GB: u64 = 5;

#[derive(Debug, Clone, PartialEq)]
pub struct Disco {
    /// como a pessoa conhece: "C:"
    pub nome: String,
    /// bytes
    pub livre: u64,
    pub precisa_gb: u64,
    /// aqui só fica o cache do driver: mudar a pasta de lugar não resolve
    pub so_driver: bool,
}

impl Disco {
    pub fn pouco(&self) -> bool {
        self.livre < self.precisa_gb << 30
    }
}

/// Os discos que o jogo usa; o da pasta vem primeiro. Vazio: não deu para ler.
pub fn discos(raiz: &Path, preparado: bool) -> Vec<Disco> {
    let ler = |p: &Path| Some((crate::pastas::disco_de(p)?, crate::pastas::espaco_livre(p)?));
    let driver = std::env::var_os("LOCALAPPDATA").and_then(|p| ler(Path::new(&p)));
    juntar(ler(raiz), driver, preparado)
}

fn juntar(pasta: Option<(String, u64)>, driver: Option<(String, u64)>, preparado: bool) -> Vec<Disco> {
    let gb = |cheio| if preparado { PREPARADO_GB } else { cheio };
    let mut v = vec![];
    let junto = matches!((&pasta, &driver), (Some(p), Some(d)) if p.0.eq_ignore_ascii_case(&d.0));
    if let Some((nome, livre)) = pasta {
        v.push(Disco { nome, livre, precisa_gb: gb(if junto { PASTA_GB + DRIVER_GB } else { PASTA_GB }), so_driver: false });
    }
    if let Some((nome, livre)) = driver.filter(|_| !junto) {
        v.push(Disco { nome, livre, precisa_gb: gb(DRIVER_GB), so_driver: true });
    }
    v
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn soma_no_mesmo_disco_e_separa_em_discos_diferentes() {
        let d = |n: &str, gb: u64| Some((n.to_string(), gb << 30));
        let pede = |v: &[Disco]| v.iter().map(|d| (d.nome.clone(), d.precisa_gb, d.so_driver, d.pouco())).collect::<Vec<_>>();
        let c = |gb, precisa, so, pouco| (if gb == 'C' { "C:" } else { "D:" }.to_string(), precisa, so, pouco);
        assert_eq!(pede(&juntar(d("C:", 29), d("c:", 29), false)), [c('C', PASTA_GB + DRIVER_GB, false, true)]);
        assert_eq!(pede(&juntar(d("C:", 30), d("C:", 30), false)), [c('C', PASTA_GB + DRIVER_GB, false, false)]);
        // pasta folgada no D:, e o C: cheio, onde o driver grava
        assert_eq!(pede(&juntar(d("D:", 500), d("C:", 3), false)), [c('D', PASTA_GB, false, false), c('C', DRIVER_GB, true, true)]);
        // já preparado: 8 GB livres bastam, 3 não
        assert_eq!(pede(&juntar(d("C:", 8), d("C:", 8), true)), [c('C', PREPARADO_GB, false, false)]);
        assert!(juntar(d("C:", 3), d("C:", 3), true)[0].pouco());
        assert_eq!((juntar(None, None, false).len(), juntar(None, d("C:", 1), false).len()), (0, 1));
    }

    #[test]
    #[cfg(windows)]
    fn le_os_discos_deste_pc() {
        let v = discos(&std::env::temp_dir().join("pasta-que-nao-existe/vblank.lab"), false);
        assert!(!v.is_empty() && v.iter().all(|d| d.nome.len() == 2 && d.nome.ends_with(':') && d.livre > 0), "{v:?}");
    }
}
