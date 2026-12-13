//! Os 12 arquivos de idioma: mesmas chaves do pt-BR, mesmos {marcadores}, sem reticências,
//! e toda chave que o checklist pode gerar existe.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use vblank_core::memoria::{Memoria, Paginacao};

fn pasta() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../ui/i18n")
}

fn ler(l: &str) -> BTreeMap<String, String> {
    let t = std::fs::read_to_string(pasta().join(format!("{l}.json"))).unwrap_or_else(|_| panic!("falta {l}.json"));
    serde_json::from_str(&t).unwrap_or_else(|e| panic!("{l}.json inválido: {e}"))
}

fn marcadores(s: &str) -> BTreeSet<String> {
    let mut v = BTreeSet::new();
    let mut resto = s;
    while let Some(i) = resto.find('{') {
        if let Some(j) = resto[i..].find('}') {
            v.insert(resto[i..i + j + 1].to_string());
            resto = &resto[i + j + 1..];
        } else {
            break;
        }
    }
    v
}

#[test]
fn idiomas_completos_e_coerentes() {
    let base = ler("pt-BR");
    for l in vblank_core::idioma::suportados() {
        let d = ler(l);
        let (kb, kd): (BTreeSet<_>, BTreeSet<_>) = (base.keys().collect(), d.keys().collect());
        assert_eq!(kb, kd, "{l}: chaves diferentes do pt-BR");
        for (k, v) in &d {
            assert!(!v.trim().is_empty(), "{l}.{k} vazio");
            assert!(!v.contains("...") && !v.contains('…'), "{l}.{k} tem reticências");
            assert_eq!(marcadores(v), marcadores(&base[k]), "{l}.{k}: marcadores diferentes");
        }
    }
}

#[test]
fn toda_chave_do_checklist_existe() {
    use vblank_core::checklist::{montar, EstadoBuild, Fatos};
    use vblank_core::dump::RelatorioDump;
    use vblank_core::sistema::{Controle, Gpu};
    let base = ler("pt-BR");
    let g = |fsr4, d3d12, dxr| Some(Gpu { nome: "x".into(), d3d12, dxr, fsr4, vram_mb: 8192, ..Default::default() });
    let dumps = [
        RelatorioDump::default(),
        RelatorioDump { encontrado: true, ..Default::default() },
        RelatorioDump { encontrado: true, faltando: vec!["a".into()], ..Default::default() },
        RelatorioDump { encontrado: true, links_fora: vec!["a".into()], ..Default::default() },
        RelatorioDump { encontrado: true, exe_conhecido: Some(false), ..Default::default() },
    ];
    let builds = [
        EstadoBuild::Ausente,
        EstadoBuild::Baixando { pct: 1 },
        EstadoBuild::Pronta { versao: "1".into() },
        EstadoBuild::Erro { codigo: "x".into() },
        EstadoBuild::SemConexao,
    ];
    let gpus = [None, g(true, true, 11), g(false, true, 11), g(false, false, 0), g(false, true, 0)];
    let disco = |livre, so_driver| vec![vblank_core::espaco::Disco { nome: "C:".into(), livre, precisa_gb: 30, so_driver }];
    let discos = [vec![], disco(1, false), disco(1 << 40, false), disco(1, true)];
    let controles = [Controle::Nenhum, Controle::Xbox, Controle::Playstation, Controle::Generico];
    for (i, d) in dumps.iter().enumerate() {
        let f = Fatos {
            pasta_criada: i % 2 == 0,
            pasta_sem_permissao: i == 1,
            dump: d.clone(),
            build: builds[i].clone(),
            gpu: gpus[i].clone(),
            discos: discos[i % 4].clone(),
            controle: controles[i % 4],
            espelhos: if i % 5 == 0 { vec!["DS4Windows", "Steam"] } else { vec![] },
            // sem leitura, paginação fixa curta e paginação desligada: todas as frases da memória precisam de texto
            memoria: [None, Some(Memoria { limite_mb: 8 << 10, em_uso_mb: 4 << 10, paginacao: Paginacao::Fixa }), Some(Memoria { limite_mb: 8 << 10, em_uso_mb: 4 << 10, paginacao: Paginacao::Desligada })][i % 3],
            preparo_pendente: i % 2 == 0,
        };
        for it in montar(&f).itens {
            assert!(base.contains_key(&it.texto), "falta a chave {}", it.texto);
            assert!(base.contains_key(&format!("chk.{}.titulo", it.id)), "falta chk.{}.titulo", it.id);
        }
    }
}

/// Todo código de erro que o núcleo ou a janela podem devolver tem uma frase própria: nada de
/// "algo deu errado" quando dá para dizer o que houve.
#[test]
fn todo_codigo_de_erro_tem_frase() {
    let base = ler("pt-BR");
    let raiz = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut codigos = BTreeSet::new();
    let mut fontes: Vec<PathBuf> = std::fs::read_dir(raiz.join("src")).unwrap().flatten().map(|e| e.path()).collect();
    fontes.push(raiz.join("../app/src/main.rs"));
    for f in fontes {
        let t = std::fs::read_to_string(&f).unwrap();
        for marca in ["Erro::novo(\"", "codigo: \""] {
            for p in t.split(marca).skip(1) {
                codigos.insert(p.split('"').next().unwrap().to_string());
            }
        }
    }
    codigos.extend(["disco_cheio", "sem_permissao", "arquivo_preso", "antivirus", "disco", "relogio", "sem_build"].map(String::from));
    // internos: não chegam à pessoa, ou a interface troca por outra frase
    for interno in ["x", "cancelado", "atualizando", "interno", "perfis", "dump_ausente", "atualizar", "recusado"] {
        codigos.remove(interno);
    }
    // limite de mensagens do suporte: a frase mora junto da tela dele (suporte.js)
    assert!(codigos.remove("muitas") && base.contains_key("sup.muitas"));
    for c in &codigos {
        let f = vblank_core::checklist::frase_da_build(c);
        assert!(base.contains_key(f), "falta {f}");
        assert!(base.contains_key(&format!("erro.{c}")) || f != "chk.build.erro", "o código {c} não tem frase");
    }
}
