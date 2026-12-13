//! Ponta a ponta: build falsa assinada servida em 127.0.0.1 → manifesto → download → SHA-256 →
//! assinatura → extração → files.json assinado → JOGAR (larp-falso grava o env recebido).

mod comum;
use comum::*;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use vblank_core::checklist::{self, EstadoBuild, Fatos};
use vblank_core::hash::{sha256_arquivo, sha256_bytes};
use vblank_core::instalacao::{self, Fase, ListaArquivos};
use vblank_core::manifesto::{self, Arquivo, Manifesto};
use vblank_core::rede::Politica;
use vblank_core::{dump, jogar, pastas, sistema};

fn larp_falso() -> PathBuf {
    // O cargo segura a trava da pasta target durante o teste, então o larp-falso é compilado antes
    // (`cargo build -p larp-falso`, feito pelo tools\testar.ps1). Ele fica ao lado da pasta deps.
    if let Some(p) = std::env::var_os("VBLANK_LARP_FALSO") {
        return PathBuf::from(p);
    }
    let eu = std::env::current_exe().unwrap();
    eu.ancestors()
        .map(|a| a.join("larp-falso.exe"))
        .find(|p| p.is_file())
        .unwrap_or_else(|| panic!("rode antes: cargo build -p larp-falso (perto de {})", eu.display()))
}

/// Monta a pasta da build falsa e devolve o zip pronto.
fn build_falsa(t: &Path, k: &ChaveTeste, versao: &str) -> Vec<u8> {
    let b = t.join("conteudo");
    std::fs::create_dir_all(b.join("bin/fsr")).unwrap();
    std::fs::copy(larp_falso(), b.join("bin/larp.exe")).unwrap();
    std::fs::write(b.join("bin/fsr/LEIA.txt"), "fsr de teste").unwrap();
    std::fs::write(b.join("perfis.json"), include_str!("../../dados/perfis.json")).unwrap();
    std::fs::write(b.join("dump-requisitos.json"), include_str!("../../dados/dump-requisitos.json")).unwrap();
    let mut arquivos = BTreeMap::new();
    for rel in ["bin/larp.exe", "bin/fsr/LEIA.txt", "perfis.json", "dump-requisitos.json"] {
        arquivos.insert(rel.to_string(), sha256_arquivo(&b.join(rel)).unwrap());
    }
    let lista = serde_json::to_string_pretty(&ListaArquivos { versao: versao.into(), arquivos }).unwrap();
    let sig = k.assinar(lista.as_bytes());
    let mut ent: Vec<(String, Vec<u8>)> = vec![
        ("files.json".into(), lista.into_bytes()),
        ("files.json.minisig".into(), sig.into_bytes()),
    ];
    for rel in ["bin/larp.exe", "bin/fsr/LEIA.txt", "perfis.json", "dump-requisitos.json"] {
        ent.push((rel.into(), std::fs::read(b.join(rel)).unwrap()));
    }
    let refs: Vec<(&str, &[u8])> = ent.iter().map(|(n, d)| (n.as_str(), d.as_slice())).collect();
    zip_com(&refs)
}

/// Publica zip + manifesto numa pasta servida; devolve a URL do manifesto.
fn publicar(srv: &Path, k_zip: &ChaveTeste, k_man: &ChaveTeste, zip: &[u8], versao: &str, serial: u64) -> String {
    let nome = format!("vblank-build-{versao}.zip");
    std::fs::write(srv.join(&nome), zip).unwrap();
    std::fs::write(srv.join(format!("{nome}.minisig")), k_zip.assinar(zip)).unwrap();
    let m = Manifesto {
        esquema: 1,
        serial,
        build: Some(Arquivo { versao: versao.into(), url: nome, sha256: sha256_bytes(zip), tamanho: zip.len() as u64, assinatura: None }),
        notas: Default::default(),
        launcher: None,
        espaco_gb: 1,
    };
    let txt = serde_json::to_string_pretty(&m).unwrap();
    std::fs::write(srv.join("latest.json"), &txt).unwrap();
    std::fs::write(srv.join("latest.json.minisig"), k_man.assinar(txt.as_bytes())).unwrap();
    format!("{}/latest.json", servir(srv.to_path_buf()))
}

const LOCAL: Politica = Politica::LOCAL;

#[test]
fn baixa_verifica_e_joga() {
    let t = Tmp::nova("e2e");
    let k = ChaveTeste::nova();
    let srv = t.0.join("srv");
    std::fs::create_dir_all(&srv).unwrap();
    let zip = build_falsa(&t.0, &k, "0.1.0-teste");
    let url = publicar(&srv, &k, &k, &zip, "0.1.0-teste", 1);

    // 1ª execução: pasta criada
    let raiz = t.0.join("vblank.lab");
    pastas::criar(&raiz).unwrap();

    // manifesto → instalar, registrando as fases
    let m = manifesto::buscar(&url, &k.chaves(), LOCAL, 0).unwrap();
    let mut fases = Vec::new();
    let info = instalacao::instalar(&m, &url, &raiz.join("builds"), &k.chaves(), LOCAL, |f, a, tot| {
        if fases.last() != Some(&f) {
            fases.push(f);
        }
        assert!(a <= tot);
        true
    })
    .unwrap();
    assert_eq!(fases, vec![Fase::Baixando, Fase::Conferindo, Fase::Extraindo, Fase::Pronto]);
    assert_eq!(info.versao, "0.1.0-teste");
    assert_eq!(instalacao::pasta_atual(&raiz.join("builds")).unwrap(), raiz.join("builds/0.1.0-teste"));
    assert!(!raiz.join("builds/.baixando-0.1.0-teste.zip").exists(), "zip temporário apagado");

    // dump falso no lugar padrão
    let req = requisitos_pequenos();
    dump_falso(&raiz.join("dump"), &req);
    let rel = dump::avaliar(Some(&raiz.join("dump")), &req, true).unwrap();
    assert!(rel.completo());

    // checklist "tudo pronto"
    let g = sistema::Gpu { nome: "AMD Radeon RX 6600M".into(), fabricante: sistema::AMD, vram_mb: 8176, d3d12: true, dxr: 11, fsr4: false, ..Default::default() };
    let c = checklist::montar(&Fatos {
        pasta_criada: pastas::criada(&raiz),
        pasta_sem_permissao: false,
        dump: rel.clone(),
        build: EstadoBuild::Pronta { versao: info.versao.clone() },
        gpu: Some(g),
        discos: vblank_core::espaco::discos(&raiz, false),
        controle: sistema::Controle::Nenhum,
        espelhos: vec![],
        memoria: None,
        preparo_pendente: false,
    });
    assert!(c.pode_jogar, "{:?}", c.itens);

    // JOGAR: variável LARP_ herdada tem que sumir
    std::env::set_var("LARP_LIXO_HERDADO", "1");
    let jogo = rel.pasta.unwrap().join("game_scarlett_master.exe");
    let pedido = jogar::Pedido { build: &info.pasta, jogo_exe: &jogo, raiz: &raiz, perfil: "leve", fsr4: false, hw: None, mod_menu: false, dred: false, threads: 40, ram_mb: Some(16_290), fabricante: 0x10DE, vram_mb: 8 * 1024, aquecer: false };
    let mut filho = jogar::iniciar(&pedido, &k.chaves(), "teste").unwrap();
    assert!(filho.wait().unwrap().success());
    let saida = std::fs::read_to_string(raiz.join("saves/larp-falso-saida.txt")).unwrap();
    let linhas: Vec<&str> = saida.lines().collect();
    let args: Vec<&str> = linhas[1..linhas.iter().position(|l| *l == "[env]").unwrap()].to_vec();
    assert_eq!(args, vec!["run", jogo.to_str().unwrap(), "--execute", "--console", "series-s", "--stream-budget", "2500", "--", "-skipToIIS"]);
    for esperado in [
        "LARP_FSR_VERSION=3".to_string(), // placa sem FSR 4 → cai para 3
        "LARP_DRAW_SCALE=0.7".to_string(), // leve = env-config2-rt
        "LARP_PRELOAD_THREADS=12".to_string(),
        format!("LARP_CACHE_DIR={}", raiz.join("cache").display()),
        format!("LARP_DATA_DIR={}", raiz.join("saves").display()),
    ] {
        assert!(linhas.contains(&esperado.as_str()), "falta {esperado}\n{saida}");
    }
    // o que tem linha no F10 (nitidez, escala, upscaler, limite de FPS...) vai para o settings.ini, nunca para o ambiente
    for v in vblank_core::f10::variaveis_com_linha() {
        assert!(!linhas.iter().any(|l| l.starts_with(&format!("{v}="))), "{v} tem linha no F10 e não pode ir no ambiente\n{saida}");
    }
    // o launcher nunca força a geração de quadros: com a variável no ambiente o larp trava a linha do menu dele
    {
        assert!(!linhas.iter().any(|l| l.starts_with("LARP_FRAME_GENERATION")), "o launcher não pode definir LARP_FRAME_GENERATION\n{saida}");
    }
    assert!(!saida.contains("LARP_LIXO_HERDADO"), "env herdado vazou");
    assert!(!saida.contains("LARP_PRELOAD=1"), "jogo normal não pode ir como aquecimento");
    assert!(raiz.join("logs/jogo-teste.log").is_file());
    println!("{saida}");

    // aquecimento: mesmo perfil, mais LARP_PRELOAD=1, log próprio
    let aq = jogar::Pedido { aquecer: true, ..pedido };
    assert!(jogar::iniciar(&aq, &k.chaves(), "aq").unwrap().wait().unwrap().success());
    let saida = std::fs::read_to_string(raiz.join("saves/larp-falso-aquecer.txt")).unwrap();
    assert!(saida.lines().any(|l| l == "LARP_PRELOAD=1") && saida.contains("LARP_DRAW_SCALE=0.7"), "{saida}");
    assert!(raiz.join("logs/aquecer-aq.log").is_file());
    let pedido = jogar::Pedido { aquecer: false, ..aq };

    // build adulterada depois de instalada: JOGAR recusa
    std::fs::write(info.pasta.join("bin/larp.exe"), b"MZ adulterado").unwrap();
    let e = jogar::iniciar(&pedido, &k.chaves(), "t2").unwrap_err();
    assert_eq!(e.codigo, "build_corrompida");
}

#[test]
fn dll_extra_na_build_e_recusada() {
    let t = Tmp::nova("e2e-dll");
    let k = ChaveTeste::nova();
    let srv = t.0.join("srv");
    std::fs::create_dir_all(&srv).unwrap();
    let zip = build_falsa(&t.0, &k, "0.2.0");
    let url = publicar(&srv, &k, &k, &zip, "0.2.0", 1);
    let raiz = t.0.join("r");
    let m = manifesto::buscar(&url, &k.chaves(), LOCAL, 0).unwrap();
    let info = instalacao::instalar(&m, &url, &raiz.join("builds"), &k.chaves(), LOCAL, |_, _, _| true).unwrap();
    std::fs::write(info.pasta.join("bin/version.dll"), b"MZ").unwrap();
    assert_eq!(instalacao::conferir_build(&info.pasta, &k.chaves()).unwrap_err().codigo, "build_corrompida");
}

#[test]
fn zip_assinado_por_outra_chave_nao_instala() {
    let t = Tmp::nova("e2e-mal");
    let k = ChaveTeste::nova();
    let intruso = ChaveTeste::nova();
    let srv = t.0.join("srv");
    std::fs::create_dir_all(&srv).unwrap();
    let zip = build_falsa(&t.0, &k, "0.1.1");
    // manifesto legítimo, mas o .minisig do zip é de outra chave
    let url = publicar(&srv, &intruso, &k, &zip, "0.1.1", 1);
    let raiz = t.0.join("r");
    let m = manifesto::buscar(&url, &k.chaves(), LOCAL, 0).unwrap();
    let e = instalacao::instalar(&m, &url, &raiz.join("builds"), &k.chaves(), LOCAL, |_, _, _| true).unwrap_err();
    assert_eq!(e.codigo, "assinatura");
    assert!(!raiz.join("builds/0.1.1").exists());
    assert!(instalacao::pasta_atual(&raiz.join("builds")).is_none());

    // zip trocado (SHA-256 diferente do manifesto)
    let srv2 = t.0.join("srv2");
    std::fs::create_dir_all(&srv2).unwrap();
    let url2 = publicar(&srv2, &k, &k, &zip, "0.1.2", 1);
    let mut z2 = zip.clone();
    let n = z2.len();
    z2[n / 2] ^= 0xFF;
    std::fs::write(srv2.join("vblank-build-0.1.2.zip"), &z2).unwrap();
    let m2 = manifesto::buscar(&url2, &k.chaves(), LOCAL, 0).unwrap();
    let e = instalacao::instalar(&m2, &url2, &raiz.join("builds"), &k.chaves(), LOCAL, |_, _, _| true).unwrap_err();
    assert_eq!(e.codigo, "sha256");
}

// ---------------------------------------------------------------- o que dá errado no PC das pessoas

fn cenario(nome: &str, versao: &str) -> (Tmp, ChaveTeste, PathBuf, String) {
    let t = Tmp::nova(nome);
    let k = ChaveTeste::nova();
    let srv = t.0.join("srv");
    std::fs::create_dir_all(&srv).unwrap();
    let zip = build_falsa(&t.0, &k, versao);
    let url = publicar(&srv, &k, &k, &zip, versao, 1);
    // pasta com acento, espaço e nome em outro alfabeto
    let raiz = t.0.join("Jogos do João & Cia/вблэнк 日本");
    (t, k, raiz, url)
}

/// Servidor que corta a conexão no meio do zip nas primeiras `cortes` vezes.
fn servir_cortando(pasta: PathBuf, cortes: usize) -> (String, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
    use std::io::{Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/latest.json", l.local_addr().unwrap());
    let pedidos = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let p = pedidos.clone();
    std::thread::spawn(move || {
        let mut faltam = cortes;
        for mut s in l.incoming().flatten() {
            let mut b = [0u8; 4096];
            let n = s.read(&mut b).unwrap_or(0);
            let txt = String::from_utf8_lossy(&b[..n]).to_string();
            let nome = txt.split(' ').nth(1).unwrap_or("/").trim_start_matches('/').to_string();
            let de: usize = txt.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("range: bytes=").and_then(|r| r.trim_end_matches('-').parse().ok())).unwrap_or(0);
            p.lock().unwrap().push(format!("{nome}@{de}"));
            let d = std::fs::read(pasta.join(&nome)).unwrap();
            let corpo = &d[de..];
            let cab = if de > 0 { format!("206 Partial Content\r\nContent-Range: bytes {de}-{}/{}", d.len() - 1, d.len()) } else { "200 OK".into() };
            let _ = write!(s, "HTTP/1.1 {cab}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", corpo.len());
            if nome.ends_with(".zip") && faltam > 0 {
                faltam -= 1;
                let _ = s.write_all(&corpo[..corpo.len() / 2]); // e desliga na cara
            } else {
                let _ = s.write_all(corpo);
            }
        }
    });
    (url, pedidos)
}

#[test]
fn internet_cai_no_meio_e_continua_de_onde_parou() {
    let (t, k, raiz, _) = cenario("queda", "0.3.0");
    let (url, pedidos) = servir_cortando(t.0.join("srv"), 1);
    let builds = raiz.join("builds");
    let m = manifesto::buscar(&url, &k.chaves(), LOCAL, 0).unwrap();
    let e = instalacao::instalar(&m, &url, &builds, &k.chaves(), LOCAL, |_, _, _| true).unwrap_err();
    assert_eq!(e.codigo, "rede");
    assert!(instalacao::pasta_atual(&builds).is_none(), "nada pela metade vira a build atual");
    instalacao::instalar(&m, &url, &builds, &k.chaves(), LOCAL, |_, _, _| true).unwrap();
    let z: Vec<String> = pedidos.lock().unwrap().iter().filter(|p| p.contains(".zip@")).cloned().collect();
    assert_eq!(z.len(), 2, "{z:?}");
    assert!(z[0].ends_with("@0") && !z[1].ends_with("@0"), "a segunda vez pede só o resto: {z:?}");
}

#[test]
fn internet_cai_na_assinatura_e_nao_baixa_tudo_de_novo() {
    let (t, k, raiz, url) = cenario("queda-sig", "0.3.1");
    let builds = raiz.join("builds");
    let sig = t.0.join("srv/vblank-build-0.3.1.zip.minisig");
    let guardada = std::fs::read(&sig).unwrap();
    std::fs::remove_file(&sig).unwrap();
    let m = manifesto::buscar(&url, &k.chaves(), LOCAL, 0).unwrap();
    assert_eq!(instalacao::instalar(&m, &url, &builds, &k.chaves(), LOCAL, |_, _, _| true).unwrap_err().codigo, "sem_build");
    assert!(instalacao::pasta_atual(&builds).is_none(), "sem assinatura não instala");
    assert_eq!(std::fs::read_dir(&builds).unwrap().count(), 1, "o zip baixado fica");
    std::fs::write(&sig, guardada).unwrap();
    std::fs::remove_file(t.0.join("srv/vblank-build-0.3.1.zip")).unwrap(); // se pedisse de novo, daria 404
    instalacao::instalar(&m, &url, &builds, &k.chaves(), LOCAL, |_, _, _| true).unwrap();
}

#[test]
fn servidor_sem_nada_publicado_nao_vira_falta_de_internet() {
    let t = Tmp::nova("vazio");
    let k = ChaveTeste::nova();
    let url = format!("{}/latest.json", comum::servir(t.0.clone()));
    assert_eq!(manifesto::buscar(&url, &k.chaves(), LOCAL, 0).unwrap_err().codigo, "sem_build");
    // e porta fechada é falta de conexão mesmo
    assert_eq!(manifesto::buscar("http://127.0.0.1:1/latest.json", &k.chaves(), LOCAL, 0).unwrap_err().codigo, "rede");
}

#[cfg(windows)]
#[test]
fn antivirus_segurando_um_arquivo_por_alguns_segundos_nao_atrapalha() {
    use std::os::windows::fs::OpenOptionsExt;
    let (_t, k, raiz, url) = cenario("preso", "0.3.2");
    let builds = raiz.join("builds");
    // uma build estragada com a mesma versão, e um arquivo dela aberto sem compartilhar
    std::fs::create_dir_all(builds.join("0.3.2/bin")).unwrap();
    let preso = builds.join("0.3.2/bin/larp.exe");
    std::fs::write(&preso, b"resto").unwrap();
    let abrir = || std::fs::OpenOptions::new().read(true).share_mode(0).open(&preso).unwrap();
    let h = abrir();
    let solta = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(1500));
        drop(h);
    });
    let m = manifesto::buscar(&url, &k.chaves(), LOCAL, 0).unwrap();
    instalacao::instalar(&m, &url, &builds, &k.chaves(), LOCAL, |_, _, _| true).unwrap();
    solta.join().unwrap();

    // preso para sempre: desiste com a frase certa, sem travar
    std::fs::write(&preso, b"resto").unwrap();
    let h = abrir();
    let e = instalacao::instalar(&m, &url, &builds, &k.chaves(), LOCAL, |_, _, _| true).unwrap_err();
    assert_eq!(e.codigo, "arquivo_preso");
    drop(h);
}

#[cfg(windows)]
#[test]
fn pasta_sem_permissao_tem_aviso_proprio() {
    let t = Tmp::nova("acl");
    let raiz = t.0.join("só leitura");
    pastas::criar(&raiz).unwrap();
    assert!(pastas::gravavel(&raiz));
    let eu = format!("{}:(OI)(CI)(WD,AD)", std::env::var("USERNAME").unwrap());
    let icacls = |args: &[&str]| assert!(std::process::Command::new("icacls").arg(&raiz).args(args).output().unwrap().status.success());
    icacls(&["/deny", &eu]);
    let (g, c, i) = (pastas::gravavel(&raiz), pastas::criar(&raiz), {
        let k = ChaveTeste::nova();
        let m = Manifesto { esquema: 1, serial: 1, build: Some(Arquivo { versao: "1.0.0".into(), url: "x.zip".into(), sha256: "a".repeat(64), tamanho: 10, assinatura: None }), notas: Default::default(), launcher: None, espaco_gb: 1 };
        std::fs::create_dir_all(t.0.join("srv")).unwrap();
        std::fs::write(t.0.join("srv/x.zip"), b"0123456789").unwrap();
        let url = format!("{}/latest.json", comum::servir(t.0.join("srv")));
        instalacao::instalar(&m, &url, &raiz.join("builds"), &k.chaves(), LOCAL, |_, _, _| true).map(|_| ())
    });
    icacls(&["/reset", "/T", "/C"]);
    assert!(!g);
    assert_eq!(c.unwrap_err().codigo, "pasta_sem_permissao");
    assert_eq!(i.unwrap_err().codigo, "sem_permissao");
}

#[cfg(windows)]
#[test]
fn segunda_copia_chama_a_primeira_e_sai() {
    let chave = format!("teste-{}", std::process::id());
    let (tx, rx) = std::sync::mpsc::channel();
    let primeira = sistema::Unica::tomar(&chave).expect("a primeira abre");
    primeira.ao_chamar(move || tx.send(()).unwrap());
    assert!(sistema::Unica::tomar(&chave.to_uppercase()).is_none(), "a segunda sai (o caminho não diferencia maiúsculas)");
    rx.recv_timeout(std::time::Duration::from_secs(5)).expect("a primeira foi chamada para a frente");
    assert!(sistema::Unica::tomar("outra pasta").is_some(), "outra configuração é outro launcher");
    drop(primeira);
    assert!(sistema::Unica::tomar(&chave).is_some(), "fechou a primeira, a próxima abre");
}

/// O larp de mentira fala como o de verdade (cores do tracing, em stderr): o leitor tem que ver cada
/// passo, e um jogo que fecha com erro deixa o motivo legível.
#[test]
fn le_os_shaders_e_o_motivo_da_queda_do_processo_de_verdade() {
    let (_t, k, raiz, url) = cenario("log", "0.3.3");
    pastas::criar(&raiz).unwrap();
    let m = manifesto::buscar(&url, &k.chaves(), LOCAL, 0).unwrap();
    let info = instalacao::instalar(&m, &url, &raiz.join("builds"), &k.chaves(), LOCAL, |_, _, _| true).unwrap();
    assert_eq!(sistema::rodando_em(&raiz.join("builds")), None);
    let exe = raiz.join("dump/game_scarlett_master.exe");
    std::fs::create_dir_all(raiz.join("dump")).unwrap();
    std::fs::write(&exe, b"x").unwrap();
    let aq = jogar::Pedido { build: &info.pasta, jogo_exe: &exe, raiz: &raiz, perfil: "leve", fsr4: true, hw: None, mod_menu: false, dred: false, threads: 8, ram_mb: None, fabricante: 0, vram_mb: 8192, aquecer: true };
    let mut f = jogar::iniciar(&aq, &k.chaves(), "x").unwrap();
    assert_eq!(sistema::rodando_em(&raiz.join("builds")), Some(f.id()), "launcher reaberto acha o jogo aberto");
    assert!(f.wait().unwrap().success());
    let passos = jogar::LeitorLog::novo(jogar::arquivo_log(&raiz, true, "x")).ler();
    use jogar::PassoShaders::*;
    assert_eq!(passos[..4], [Montando { feito: 6, total: 6, pct: None, resta: None }, Montando { feito: 100, total: 3500, pct: None, resta: None }, Fila { total: 4000 }, Montando { feito: 200, total: 4000, pct: None, resta: None }]);
    assert!(passos.contains(&Montando { feito: 4000, total: 4000, pct: None, resta: None }));
    assert_eq!(passos.last(), Some(&Gravados));

    std::fs::write(raiz.join("saves/larp-falso-falhar"), "").unwrap();
    let s = jogar::iniciar(&jogar::Pedido { aquecer: false, ..aq }, &k.chaves(), "y").unwrap().wait().unwrap();
    assert_eq!(s.code(), Some(3));
    let fim = jogar::fim_do_log(&jogar::arquivo_log(&raiz, false, "y"), 12);
    assert_eq!(fim.last().unwrap(), "2026-12-12T04:00:00.000000Z ERROR larp_gpu::host: the host device was lost");
}

/// Disco cheio de verdade: aponte VBLANK_DISCO_PEQUENO para um volume pequeno e vazio (um VHD de 150 MB).
#[test]
#[ignore]
fn disco_cheio_de_verdade() {
    let d = PathBuf::from(std::env::var("VBLANK_DISCO_PEQUENO").expect("VBLANK_DISCO_PEQUENO"));
    let (t, k, _, url) = cenario("cheio", "0.4.0");
    let encher = d.join("cheio.bin");
    let livre = pastas::espaco_livre(&d).unwrap();
    std::fs::File::create(&encher).unwrap().set_len(livre - 1024 * 1024).unwrap();

    // acaba no meio da gravação
    std::fs::write(t.0.join("srv/grande.bin"), vec![7u8; 8 << 20]).unwrap();
    let e = vblank_core::rede::baixar_arquivo(&url.replace("latest.json", "grande.bin"), &d.join("grande.bin"), 8 << 20, LOCAL, |_, _| true).unwrap_err();
    assert_eq!(e.codigo, "disco_cheio", "{e}");
    let _ = std::fs::remove_file(d.join("grande.bin"));

    // e o launcher avisa antes de começar; com espaço, segue
    let m = manifesto::buscar(&url, &k.chaves(), LOCAL, 0).unwrap();
    let instalar = || instalacao::instalar(&m, &url, &d.join("vblank.lab/builds"), &k.chaves(), LOCAL, |_, _, _| true);
    assert_eq!(instalar().unwrap_err().codigo, "disco_cheio");
    std::fs::remove_file(&encher).unwrap();
    instalar().unwrap();
}

/// Fechar o jogo é com ele: com a janela já fechada, o processo fica vivo até o save terminar (patch 532, até
/// 120 s), e o launcher só espera. Nem largar o processo (launcher fechado no meio) o encerra.
#[test]
fn save_em_gravacao_nunca_e_cortado() {
    let (_t, k, raiz, url) = cenario("save", "0.3.4");
    pastas::criar(&raiz).unwrap();
    let m = manifesto::buscar(&url, &k.chaves(), LOCAL, 0).unwrap();
    let info = instalacao::instalar(&m, &url, &raiz.join("builds"), &k.chaves(), LOCAL, |_, _, _| true).unwrap();
    let exe = raiz.join("dump/game_scarlett_master.exe");
    std::fs::create_dir_all(raiz.join("dump")).unwrap();
    std::fs::write(&exe, b"x").unwrap();
    std::fs::write(raiz.join("saves/larp-falso-janela"), "1 0 0 4").unwrap();
    let p = jogar::Pedido { build: &info.pasta, jogo_exe: &exe, raiz: &raiz, perfil: "leve", fsr4: true, hw: None, mod_menu: false, dred: false, threads: 8, ram_mb: None, fabricante: 0, vram_mb: 8192, aquecer: false };
    let filho = jogar::iniciar(&p, &k.chaves(), "x").unwrap();
    let pid = filho.id();
    drop(filho); // o launcher fechou no meio da partida
    let save = raiz.join("saves/larp-falso-save.txt");
    let inicio = std::time::Instant::now();
    while std::fs::read_to_string(&save).unwrap_or_default() != "gravando" {
        assert!(inicio.elapsed().as_secs() < 60, "o jogo não chegou a gravar");
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert_eq!(sistema::rodando_em(&raiz.join("builds")), Some(pid), "sem janela, mas ainda aberto");
    sistema::esperar(pid); // o launcher reaberto
    assert_eq!(std::fs::read_to_string(&save).unwrap(), "inteiro");
}
