//! O checklist da tela: função pura de "fatos" → itens (✔ / ⏳ / ✖ / !) com chave de texto.
//! A interface só traduz a chave; a lógica fica aqui e é testada.

use crate::dump::RelatorioDump;
use crate::sistema::{Controle, Gpu};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Estado {
    Ok,
    Pendente,
    Erro,
    Aviso,
    /// só informa; nunca bloqueia nem conta como problema
    Info,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum EstadoBuild {
    Ausente,
    Baixando { pct: u8 },
    Pronta { versao: String },
    Erro { codigo: String },
    SemConexao,
}

#[derive(Debug, Clone)]
pub struct Fatos {
    pub pasta_criada: bool,
    /// a pasta existe, mas o Windows não deixa gravar nela
    pub pasta_sem_permissao: bool,
    pub dump: RelatorioDump,
    pub build: EstadoBuild,
    pub gpu: Option<Gpu>,
    /// vazio: não deu para ler
    pub discos: Vec<crate::espaco::Disco>,
    pub controle: Controle,
    /// DS4Windows/Steam abertos (cópia virtual do controle, que o jogo esconde)
    pub espelhos: Vec<&'static str>,
    /// limite de memória do Windows (RAM + paginação); `None`: não deu para ler
    pub memoria: Option<crate::memoria::Memoria>,
    /// o preparo dos efeitos ainda vai acontecer (pede mais memória)
    pub preparo_pendente: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Item {
    pub id: &'static str,
    pub estado: Estado,
    /// chave no arquivo de idioma; a interface monta "chk.<id>.titulo" + esta frase
    pub texto: String,
    pub dados: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Checklist {
    pub itens: Vec<Item>,
    pub pode_jogar: bool,
}

fn item(id: &'static str, estado: Estado, texto: &str, dados: &[(&str, String)]) -> Item {
    Item {
        id,
        estado,
        texto: texto.to_string(),
        dados: dados.iter().map(|(k, v)| (k.to_string(), v.clone())).collect(),
    }
}

const GB: u64 = 1024 * 1024 * 1024;

/// Cada motivo de a build não estar pronta tem a sua frase, com o que fazer.
pub fn frase_da_build(codigo: &str) -> &'static str {
    match codigo {
        "disco_cheio" => "erro.disco_cheio",
        "sem_permissao" | "pasta_sem_permissao" => "erro.sem_permissao",
        "arquivo_preso" => "erro.arquivo_preso",
        "antivirus" => "erro.antivirus",
        "relogio" => "erro.relogio",
        "sem_build" => "erro.sem_build",
        "manifesto_velho" => "erro.manifesto_velho",
        "assinatura" => "erro.assinatura",
        "build_corrompida" => "erro.build_corrompida",
        "sha256" | "download_tamanho" | "extrair" | "formato" | "caminho_invalido" | "build" | "manifesto" | "perfis" => "erro.download_ruim",
        _ => "chk.build.erro",
    }
}

pub fn montar(f: &Fatos) -> Checklist {
    use Estado::*;
    let mut v = Vec::new();

    v.push(if f.pasta_sem_permissao {
        item("pasta", Erro, "chk.pasta.sem_permissao", &[])
    } else if f.pasta_criada {
        item("pasta", Ok, "chk.pasta.ok", &[])
    } else {
        item("pasta", Pendente, "chk.pasta.falta", &[])
    });

    v.push(if f.dump.encontrado {
        item("dump", Ok, "chk.dump.ok", &[])
    } else {
        item("dump", Erro, "chk.dump.falta", &[])
    });

    let d = &f.dump;
    let lista = |x: &Vec<String>| x.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
    v.push(if !d.encontrado {
        item("completo", Pendente, "chk.completo.espera", &[])
    } else if !d.links_fora.is_empty() {
        item("completo", Erro, "chk.completo.links", &[("lista", lista(&d.links_fora))])
    } else if !d.faltando.is_empty() || !d.incompletos.is_empty() {
        let mut todos = d.faltando.clone();
        todos.extend(d.incompletos.clone());
        item("completo", Erro, "chk.completo.falta", &[("n", todos.len().to_string()), ("lista", lista(&todos))])
    } else if d.exe_conhecido == Some(false) {
        item("completo", Aviso, "chk.completo.outra_versao", &[])
    } else {
        item("completo", Ok, "chk.completo.ok", &[])
    });

    v.push(match &f.build {
        EstadoBuild::Pronta { versao } => item("build", Ok, "chk.build.ok", &[("versao", versao.clone())]),
        EstadoBuild::Baixando { pct } => item("build", Pendente, "chk.build.baixando", &[("pct", pct.to_string())]),
        EstadoBuild::Ausente => item("build", Pendente, "chk.build.falta", &[]),
        EstadoBuild::SemConexao => item("build", Erro, "chk.build.sem_conexao", &[]),
        EstadoBuild::Erro { codigo } => item("build", Erro, frase_da_build(codigo), &[("codigo", codigo.clone())]),
    });

    match &f.gpu {
        None => {
            v.push(item("gpu", Erro, "chk.gpu.nenhuma", &[]));
            v.push(item("upscaler", Pendente, "chk.upscaler.espera", &[]));
        }
        Some(g) => {
            let dados = [
                ("nome", g.nome.clone()),
                ("vram", format!("{:.0}", g.vram_mb as f64 / 1024.0)),
                ("driver", g.driver.clone()),
            ];
            v.push(if !g.d3d12 {
                item("gpu", Erro, "chk.gpu.sem_d3d12", &dados)
            } else if g.dxr == 0 {
                item("gpu", Aviso, "chk.gpu.sem_rt", &dados)
            } else {
                item("gpu", Ok, "chk.gpu.ok", &dados)
            });
            v.push(if g.fsr4 {
                item("upscaler", Ok, "chk.upscaler.fsr4", &[])
            } else {
                item("upscaler", Aviso, "chk.upscaler.fsr3", &[])
            });
        }
    }

    // pouco espaço avisa, mas não bloqueia: só D3D12 e o dump bloqueiam
    v.push(match (f.discos.iter().find(|d| d.pouco()), f.discos.first()) {
        (Some(d), _) => item(
            "disco",
            Aviso,
            if d.so_driver { "chk.disco.pouco_driver" } else { "chk.disco.pouco" },
            &[("livre", (d.livre / GB).to_string()), ("precisa", d.precisa_gb.to_string()), ("disco", d.nome.clone())],
        ),
        (None, Some(d)) => item("disco", Ok, "chk.disco.ok", &[("livre", (d.livre / GB).to_string())]),
        (None, None) => item("disco", Pendente, "chk.disco.espera", &[]),
    });

    // memória do Windows: só aparece quando há risco real; avisa, nunca bloqueia
    if let Some(r) = crate::memoria::risco(f.memoria, f.preparo_pendente) {
        let dados = [("livre", r.livre_gb.to_string()), ("precisa", r.precisa_gb.to_string())];
        v.push(item("memoria", Aviso, if r.desligada { "chk.memoria.desligada" } else { "chk.memoria.pouca" }, &dados));
    }

    // controle: opcional e informativo (o jogo troca teclado/mouse e controle sozinho)
    v.push(match f.controle {
        Controle::Nenhum => item("controle", Info, "chk.controle.nenhum", &[]),
        _ if !f.espelhos.is_empty() => item("controle", Ok, "chk.controle.duplicado", &[("programa", f.espelhos.join(", "))]),
        Controle::Xbox => item("controle", Ok, "chk.controle.xbox", &[]),
        Controle::Playstation => item("controle", Ok, "chk.controle.playstation", &[]),
        Controle::Generico => item("controle", Ok, "chk.controle.generico", &[]),
    });

    let pode_jogar = v.iter().all(|i| matches!(i.estado, Ok | Aviso | Info));
    Checklist { itens: v, pode_jogar }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn gpu_boa() -> Gpu {
        Gpu { nome: "AMD Radeon RX 6600M".into(), fabricante: 0x1002, vram_mb: 8176, d3d12: true, dxr: 11, fsr4: true, driver: "32.0".into(), ..Default::default() }
    }

    fn disco(nome: &str, livre_gb: u64, precisa_gb: u64, so_driver: bool) -> crate::espaco::Disco {
        crate::espaco::Disco { nome: nome.into(), livre: livre_gb * GB, precisa_gb, so_driver }
    }

    fn tudo_pronto() -> Fatos {
        Fatos {
            pasta_criada: true,
            pasta_sem_permissao: false,
            dump: RelatorioDump { encontrado: true, exe_conhecido: Some(true), ..Default::default() },
            build: EstadoBuild::Pronta { versao: "0.1.0".into() },
            gpu: Some(gpu_boa()),
            discos: vec![disco("C:", 100, 30, false)],
            controle: Controle::Xbox,
            espelhos: vec![],
            memoria: None,
            preparo_pendente: false,
        }
    }

    fn estado(c: &Checklist, id: &str) -> Estado {
        c.itens.iter().find(|i| i.id == id).unwrap().estado
    }

    #[test]
    fn tudo_pronto_libera_jogar() {
        let c = montar(&tudo_pronto());
        assert!(c.pode_jogar);
        assert_eq!(c.itens.len(), 8);
        assert!(c.itens.iter().all(|i| i.estado == Estado::Ok));
    }

    #[test]
    fn memoria_so_aparece_com_risco_e_nunca_bloqueia() {
        use crate::memoria::{Memoria, Paginacao};
        let mem = |limite_gb: u64, uso_gb: u64, p| Some(Memoria { limite_mb: limite_gb * 1024, em_uso_mb: uso_gb * 1024, paginacao: p });
        let tem = |c: &Checklist| c.itens.iter().any(|i| i.id == "memoria");
        // 16 GB com paginação do Windows: nenhum item
        let mut f = tudo_pronto();
        f.memoria = mem(24, 7, Paginacao::Gerenciada);
        f.preparo_pendente = true;
        assert!(!tem(&montar(&f)));
        // 32 GB + 5 fixos, primeira vez: aviso, e o Jogar continua liberado
        f.memoria = mem(37, 8, Paginacao::Fixa);
        let c = montar(&f);
        let i = c.itens.iter().find(|i| i.id == "memoria").unwrap();
        assert_eq!((i.estado, i.texto.as_str(), i.dados["livre"].as_str(), i.dados["precisa"].as_str()), (Estado::Aviso, "chk.memoria.pouca", "29", "31"));
        assert!(c.pode_jogar);
        // paginação desligada: frase própria
        f.memoria = mem(16, 6, Paginacao::Desligada);
        f.preparo_pendente = false;
        let c = montar(&f);
        assert_eq!(c.itens.iter().find(|i| i.id == "memoria").unwrap().texto, "chk.memoria.desligada");
        assert!(c.pode_jogar);
        // leitura falhou: sem item e sem erro
        f.memoria = None;
        assert!(!tem(&montar(&f)));
    }

    #[test]
    fn nada_pronto() {
        let f = Fatos { pasta_criada: false, pasta_sem_permissao: false, dump: RelatorioDump::default(), build: EstadoBuild::Ausente, gpu: None, discos: vec![], controle: Controle::Nenhum, espelhos: vec![], memoria: None, preparo_pendente: false };
        let c = montar(&f);
        assert!(!c.pode_jogar);
        assert_eq!(estado(&c, "pasta"), Estado::Pendente);
        assert_eq!(estado(&c, "dump"), Estado::Erro);
        assert_eq!(estado(&c, "completo"), Estado::Pendente);
    }

    #[test]
    fn dump_incompleto_bloqueia_e_lista() {
        let mut f = tudo_pronto();
        f.dump.faltando = vec!["levels.rpf".into(), "data\\".into()];
        f.dump.incompletos = vec!["audio.rpf".into()];
        let c = montar(&f);
        assert!(!c.pode_jogar);
        let i = c.itens.iter().find(|i| i.id == "completo").unwrap();
        assert_eq!(i.estado, Estado::Erro);
        assert_eq!(i.dados["n"], "3");
        assert_eq!(i.dados["lista"], "levels.rpf, data\\, audio.rpf");
    }

    #[test]
    fn link_para_fora_bloqueia() {
        let mut f = tudo_pronto();
        f.dump.links_fora = vec!["levels.rpf".into()];
        let c = montar(&f);
        assert_eq!(estado(&c, "completo"), Estado::Erro);
        assert!(!c.pode_jogar);
    }

    #[test]
    fn sem_fsr4_e_outra_versao_so_avisam() {
        let mut f = tudo_pronto();
        let mut g = gpu_boa();
        g.fsr4 = false;
        g.nome = "NVIDIA GeForce RTX 3060".into();
        f.gpu = Some(g);
        f.dump.exe_conhecido = Some(false);
        let c = montar(&f);
        assert_eq!(estado(&c, "upscaler"), Estado::Aviso);
        assert_eq!(estado(&c, "completo"), Estado::Aviso);
        assert!(c.pode_jogar, "aviso nunca bloqueia");
    }

    #[test]
    fn sem_d3d12_bloqueia_pouco_espaco_so_avisa() {
        let mut f = tudo_pronto();
        f.gpu.as_mut().unwrap().d3d12 = false;
        assert!(!montar(&f).pode_jogar);
        let mut f = tudo_pronto();
        f.discos = vec![disco("C:", 5, 30, false)];
        let c = montar(&f);
        assert_eq!(estado(&c, "disco"), Estado::Aviso);
        assert!(c.pode_jogar);
        // o disco da pasta está folgado, mas o do driver não
        f.discos = vec![disco("D:", 500, 10, false), disco("C:", 3, 20, true)];
        let c = montar(&f);
        let i = c.itens.iter().find(|i| i.id == "disco").unwrap();
        assert_eq!((i.estado, i.texto.as_str(), i.dados["disco"].as_str(), i.dados["livre"].as_str()), (Estado::Aviso, "chk.disco.pouco_driver", "C:", "3"));
        assert!(c.pode_jogar);
    }

    #[test]
    fn sem_controle_so_informa() {
        let mut f = tudo_pronto();
        f.controle = Controle::Nenhum;
        let c = montar(&f);
        assert_eq!(estado(&c, "controle"), Estado::Info);
        assert!(c.pode_jogar, "controle nunca bloqueia");
        f.controle = Controle::Playstation;
        let c = montar(&f);
        assert_eq!(c.itens.iter().find(|i| i.id == "controle").unwrap().texto, "chk.controle.playstation");
        f.espelhos = vec!["DS4Windows"];
        let c = montar(&f);
        let it = c.itens.iter().find(|i| i.id == "controle").unwrap();
        assert_eq!((it.texto.as_str(), it.estado), ("chk.controle.duplicado", Estado::Ok));
        assert!(c.pode_jogar);
    }

    #[test]
    fn baixando_mostra_porcentagem() {
        let mut f = tudo_pronto();
        f.build = EstadoBuild::Baixando { pct: 42 };
        let c = montar(&f);
        let i = c.itens.iter().find(|i| i.id == "build").unwrap();
        assert_eq!(i.estado, Estado::Pendente);
        assert_eq!(i.dados["pct"], "42");
        assert!(!c.pode_jogar);
    }
}
