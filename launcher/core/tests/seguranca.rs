//! Assinatura válida/inválida, manifesto, extração segura e validação do dump falso.

mod comum;
use comum::*;
use std::path::Path;
use vblank_core::assinatura::Chaves;
use vblank_core::dump::{self, Requisitos};
use vblank_core::extrair::{extrair, Limites};
use vblank_core::manifesto::{Arquivo, Manifesto};

// ---------- assinatura ----------

#[test]
fn chave_oficial_embutida_carrega() {
    let _ = Chaves::oficial();
}

#[test]
fn assinatura_valida_passa_e_invalida_falha() {
    let k = ChaveTeste::nova();
    let dados = b"build 0.1.0".to_vec();
    let sig = k.assinar(&dados);
    assert!(k.chaves().verificar(&dados, &sig).is_ok());

    let mut adulterado = dados.clone();
    adulterado[0] ^= 1;
    assert!(k.chaves().verificar(&adulterado, &sig).is_err(), "dado alterado");

    let outra = ChaveTeste::nova();
    assert!(outra.chaves().verificar(&dados, &sig).is_err(), "chave errada");
    assert!(Chaves::oficial().verificar(&dados, &sig).is_err(), "chave oficial não aceita assinatura de teste");
    assert!(k.chaves().verificar(&dados, "lixo").is_err(), "assinatura malformada");
    assert!(k.chaves().verificar(&dados, &"x".repeat(10_000)).is_err(), "assinatura enorme");
}

#[test]
fn assinatura_de_arquivo_em_blocos() {
    let t = Tmp::nova("sigarq");
    let k = ChaveTeste::nova();
    let dados: Vec<u8> = (0..3_000_000u32).map(|i| (i % 251) as u8).collect();
    let p = t.0.join("b.zip");
    std::fs::write(&p, &dados).unwrap();
    let sig = k.assinar(&dados);
    assert!(k.chaves().verificar_arquivo(&p, &sig).is_ok());
    let mut d2 = dados.clone();
    d2[2_999_999] ^= 0xFF;
    std::fs::write(&p, &d2).unwrap();
    assert!(k.chaves().verificar_arquivo(&p, &sig).is_err());
}

// ---------- manifesto ----------

fn manifesto_exemplo() -> Manifesto {
    Manifesto {
        esquema: 1,
        serial: 5,
        build: Some(Arquivo { versao: "0.1.0".into(), url: "b.zip".into(), sha256: "a".repeat(64), tamanho: 10, assinatura: None }),
        notas: Default::default(),
        launcher: None,
        espaco_gb: 20,
    }
}

#[test]
fn manifesto_assinado_e_adulterado() {
    let k = ChaveTeste::nova();
    let txt = serde_json::to_string(&manifesto_exemplo()).unwrap();
    let sig = k.assinar(txt.as_bytes());
    assert_eq!(Manifesto::de_texto(&txt, &sig, &k.chaves()).unwrap(), manifesto_exemplo());
    let ruim = txt.replace("b.zip", "x.zip");
    assert!(Manifesto::de_texto(&ruim, &sig, &k.chaves()).is_err());
}

#[test]
fn manifesto_com_campos_ruins_falha_mesmo_assinado() {
    let k = ChaveTeste::nova();
    for mexe in [
        |m: &mut Manifesto| m.build.as_mut().unwrap().sha256 = "zz".into(),
        |m: &mut Manifesto| m.build.as_mut().unwrap().versao = "../../x".into(),
        |m: &mut Manifesto| m.build.as_mut().unwrap().tamanho = 0,
        |m: &mut Manifesto| m.esquema = 9,
    ] {
        let mut m = manifesto_exemplo();
        mexe(&mut m);
        let txt = serde_json::to_string(&m).unwrap();
        assert!(Manifesto::de_texto(&txt, &k.assinar(txt.as_bytes()), &k.chaves()).is_err());
    }
}

#[test]
fn manifesto_velho_e_recusado() {
    let t = Tmp::nova("serial");
    let k = ChaveTeste::nova();
    let txt = serde_json::to_string(&manifesto_exemplo()).unwrap();
    std::fs::write(t.0.join("latest.json"), &txt).unwrap();
    std::fs::write(t.0.join("latest.json.minisig"), k.assinar(txt.as_bytes())).unwrap();
    let base = servir(t.0.clone());
    let pol = vblank_core::rede::Politica::LOCAL;
    let url = format!("{base}/latest.json");
    assert!(vblank_core::manifesto::buscar(&url, &k.chaves(), pol, 5).is_ok());
    let e = vblank_core::manifesto::buscar(&url, &k.chaves(), pol, 6).unwrap_err();
    assert_eq!(e.codigo, "manifesto_velho");
    // e sem liberar o local, http é recusado
    assert!(vblank_core::manifesto::buscar(&url, &k.chaves(), vblank_core::rede::Politica::PRODUCAO, 0).is_err());
}

// ---------- extração ----------

fn extrai(entradas: &[(&str, &[u8])], t: &Tmp) -> Result<Vec<String>, vblank_core::Erro> {
    let z = t.0.join("x.zip");
    std::fs::write(&z, zip_com(entradas)).unwrap();
    extrair(&z, &t.0.join("dest"), Limites::default())
}

#[test]
fn extracao_normal() {
    let t = Tmp::nova("ext-ok");
    let n = extrai(&[("bin/larp.exe", b"MZ"), ("perfis.json", b"{}"), ("bin/fsr/a.dll", b"x")], &t).unwrap();
    assert_eq!(n.len(), 3);
    assert_eq!(std::fs::read(t.0.join("dest/bin/larp.exe")).unwrap(), b"MZ");
}

#[test]
fn extracao_recusa_path_traversal_e_nao_deixa_lixo() {
    for ruim in ["../fora.txt", "bin/../../fora.txt", "/abs.txt", "C:/fora.txt", "bin\\..\\..\\fora.txt", "a/b:ads", "bin/nul", "x/"] {
        let t = Tmp::nova("ext-mal");
        let entradas: Vec<(&str, &[u8])> = if ruim == "x/" {
            vec![("ok.txt", b"1"), ("OK.TXT", b"2")] // repetida só mudando maiúsculas
        } else {
            vec![("ok.txt", b"1"), (ruim, b"mal")]
        };
        assert!(extrai(&entradas, &t).is_err(), "deveria recusar {ruim}");
        assert!(!t.0.join("fora.txt").exists(), "{ruim} escapou");
        assert!(!t.0.join("dest").exists(), "{ruim}: destino parcial não foi apagado");
    }
}

#[test]
fn extracao_recusa_link_simbolico() {
    let t = Tmp::nova("ext-link");
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        z.add_symlink("bin/link", "C:/Windows/System32", zip::write::SimpleFileOptions::default()).unwrap();
        z.finish().unwrap();
    }
    let p = t.0.join("l.zip");
    std::fs::write(&p, buf.into_inner()).unwrap();
    assert!(extrair(&p, &t.0.join("dest"), Limites::default()).is_err());
}

#[test]
fn extracao_recusa_bomba() {
    let t = Tmp::nova("ext-bomba");
    let zeros = vec![0u8; 40 * 1024 * 1024];
    assert!(extrai(&[("bomba.bin", &zeros)], &t).is_err());
    let lim = Limites { max_total: 1024, ..Default::default() };
    let z = t.0.join("y.zip");
    std::fs::write(&z, zip_com(&[("a.bin", &[7u8; 4096])])).unwrap();
    assert!(extrair(&z, &t.0.join("d2"), lim).is_err(), "limite total");
}

#[test]
fn extracao_recusa_destino_com_coisas() {
    let t = Tmp::nova("ext-cheio");
    std::fs::create_dir_all(t.0.join("dest")).unwrap();
    std::fs::write(t.0.join("dest/velho.txt"), b"x").unwrap();
    assert!(extrai(&[("a.txt", b"1")], &t).is_err());
    assert!(t.0.join("dest/velho.txt").exists(), "não pode apagar o que já existia");
}

// ---------- dump ----------

#[test]
fn requisitos_reais_carregam() {
    let r = Requisitos::padrao();
    assert_eq!(r.exe, "game_scarlett_master.exe");
    assert!(r.arquivos.iter().any(|a| a.nome == "levels.rpf"));
    assert!(r.pastas.iter().any(|p| p.nome == "pack"));
}

#[test]
fn dump_falso_completo() {
    let t = Tmp::nova("dump-ok");
    let req = requisitos_pequenos();
    dump_falso(&t.0, &req);
    let r = dump::avaliar(Some(&t.0), &req, true).unwrap();
    assert!(r.completo(), "{r:?}");
}

#[test]
fn dump_ausente_incompleto_e_em_subpasta() {
    let t = Tmp::nova("dump-ruim");
    let req = requisitos_pequenos();
    // pasta vazia: não encontrado
    let r = dump::avaliar(Some(&t.0), &req, false).unwrap();
    assert!(!r.encontrado);
    assert!(dump::avaliar(None, &req, false).unwrap() == Default::default());

    // dentro de uma subpasta (como "GTA6 - Xbox"), com nomes em minúsculas
    let sub = t.0.join("GTA6 - Xbox");
    dump_falso(&sub, &req);
    std::fs::rename(sub.join("MicrosoftGame.Config"), sub.join("microsoftgame.config")).unwrap();
    let r = dump::avaliar(Some(&t.0), &req, false).unwrap();
    assert!(r.completo(), "{r:?}");
    assert_eq!(r.pasta.as_deref(), Some(sub.as_path()));

    std::fs::remove_file(sub.join("levels.rpf")).unwrap();
    std::fs::File::create(sub.join("audio.rpf")).unwrap().set_len(0).unwrap();
    std::fs::remove_dir_all(sub.join("pack")).unwrap();
    let r = dump::avaliar(Some(&t.0), &req, false).unwrap();
    assert!(!r.completo());
    assert!(r.faltando.contains(&"levels.rpf".to_string()), "{r:?}");
    assert!(r.faltando.contains(&"pack\\".to_string()), "{r:?}");
    assert!(r.incompletos.contains(&"audio.rpf".to_string()), "{r:?}");
}

#[test]
fn dump_com_juncao_para_fora_e_recusado() {
    let t = Tmp::nova("dump-link");
    let req = requisitos_pequenos();
    let dumpd = t.0.join("dump");
    dump_falso(&dumpd, &req);
    // troca a pasta data por uma junção (não precisa de admin) apontando para fora do dump
    let fora = t.0.join("fora");
    std::fs::create_dir_all(&fora).unwrap();
    for i in 0..3 {
        std::fs::write(fora.join(format!("s{i}")), vec![1u8; 2 * 1024 * 1024]).unwrap();
    }
    std::fs::remove_dir_all(dumpd.join("data")).unwrap();
    let ok = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(dumpd.join("data"))
        .arg(&fora)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    assert!(ok, "mklink /J falhou");
    let r = dump::avaliar(Some(&dumpd), &req, false).unwrap();
    assert!(r.links_fora.contains(&"data\\".to_string()), "{r:?}");
    assert!(!r.completo());
    // junção apontando para dentro do próprio dump é aceita
    std::fs::remove_dir(dumpd.join("data")).unwrap();
    std::fs::create_dir_all(dumpd.join("real")).unwrap();
    for i in 0..3 {
        std::fs::write(dumpd.join("real").join(format!("s{i}")), vec![1u8; 2 * 1024 * 1024]).unwrap();
    }
    std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).arg(dumpd.join("data")).arg(dumpd.join("real")).output().unwrap();
    let r = dump::avaliar(Some(&dumpd), &req, false).unwrap();
    assert!(r.links_fora.is_empty(), "{r:?}");
    let _ = std::fs::remove_dir(dumpd.join("data"));
    let _ = Path::new("");
}

/// Só no PC principal: confere que a chave do cofre (vblank-assinar) bate com a pública embutida.
///   VBLANK_TESTE_ARQ=<arquivo assinado> cargo test -p vblank-core --test seguranca -- --ignored
#[test]
#[ignore]
fn chave_do_cofre_bate_com_a_embutida() {
    let arq = std::env::var("VBLANK_TESTE_ARQ").expect("VBLANK_TESTE_ARQ");
    let dados = std::fs::read(&arq).unwrap();
    let sig = std::fs::read_to_string(format!("{arq}.minisig")).unwrap();
    Chaves::oficial().verificar(&dados, &sig).unwrap();
    Chaves::oficial().verificar_arquivo(Path::new(&arq), &sig).unwrap();
}

#[test]
fn download_retoma_de_onde_parou() {
    let t = comum::Tmp::nova("retoma");
    let srv_dir = t.0.join("srv");
    std::fs::create_dir_all(&srv_dir).unwrap();
    let dados: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
    std::fs::write(srv_dir.join("a.bin"), &dados).unwrap();
    std::fs::write(srv_dir.join("sem-range.bin"), &dados).unwrap();
    let url = comum::servir(srv_dir);
    let pol = vblank_core::rede::Politica::LOCAL;
    let n = dados.len() as u64;

    // pedaço já baixado: pede só o resto e o primeiro progresso já começa do pedaço
    let dest = t.0.join("a.parte");
    std::fs::write(&dest, &dados[..100_000]).unwrap();
    let mut primeiro = None;
    vblank_core::rede::baixar_arquivo(&format!("{url}/a.bin"), &dest, n, pol, |a, _| { primeiro.get_or_insert(a); true }).unwrap();
    assert_eq!(primeiro, Some(100_000));
    assert_eq!(std::fs::read(&dest).unwrap(), dados);

    // servidor sem Range: recomeça do zero e o resultado continua certo
    let dest2 = t.0.join("b.parte");
    std::fs::write(&dest2, b"lixo que nao e o comeco").unwrap();
    vblank_core::rede::baixar_arquivo(&format!("{url}/sem-range.bin"), &dest2, n, pol, |_, _| true).unwrap();
    assert_eq!(std::fs::read(&dest2).unwrap(), dados);

    // arquivo local maior que o anunciado: descarta e baixa de novo
    let dest3 = t.0.join("c.parte");
    std::fs::write(&dest3, vec![7u8; 400_000]).unwrap();
    vblank_core::rede::baixar_arquivo(&format!("{url}/a.bin"), &dest3, n, pol, |_, _| true).unwrap();
    assert_eq!(std::fs::read(&dest3).unwrap(), dados);

    // cancelado no meio: o pedaço fica para depois
    let dest4 = t.0.join("d.parte");
    let e = vblank_core::rede::baixar_arquivo(&format!("{url}/a.bin"), &dest4, n, pol, |a, _| a < 200_000).unwrap_err();
    assert_eq!(e.codigo, "cancelado");
    let parcial = std::fs::metadata(&dest4).unwrap().len();
    assert!(parcial > 0 && parcial < n);
    vblank_core::rede::baixar_arquivo(&format!("{url}/a.bin"), &dest4, n, pol, |_, _| true).unwrap();
    assert_eq!(std::fs::read(&dest4).unwrap(), dados);
}

/// O launcher nunca encerra o jogo nem outro processo: um save pode estar no meio da gravação.
#[test]
fn nada_no_launcher_encerra_processos() {
    fn fontes(d: &std::path::Path, v: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(d).unwrap().flatten() {
            if e.file_type().unwrap().is_dir() {
                fontes(&e.path(), v);
            } else {
                v.push(e.path());
            }
        }
    }
    let ws = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut v = vec![];
    fontes(&ws.join("app/src"), &mut v);
    fontes(&ws.join("core/src"), &mut v);
    assert!(v.iter().any(|f| f.ends_with("sono.rs")) && v.iter().any(|f| f.ends_with("jogar.rs")));
    let proibidos = [".kill(", "Child::kill", "kill_on_drop", "TerminateProcess", "TerminateThread", "TerminateJobObject", "NtTerminate", "CreateJobObject", "AssignProcessToJobObject", "PROCESS_TERMINATE", "PROCESS_ALL_ACCESS", "DebugActiveProcess", "GenerateConsoleCtrlEvent", "ExitWindows", "EndTask", "WM_CLOSE", "WM_QUIT", "WM_ENDSESSION", "taskkill", "Stop-Process"];
    for f in &v {
        let t = std::fs::read_to_string(f).unwrap().to_lowercase();
        for p in proibidos {
            assert!(!t.contains(&p.to_lowercase()), "{} tem {p}", f.display());
        }
    }
}
