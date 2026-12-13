//! PCs simulados: para cada placa e processador, o conjunto final de variáveis de ambiente e de linhas do
//! `settings.ini` que cada perfil manda, e nenhuma combinação proibida.

use std::collections::BTreeMap;
use vblank_core::f10;
use vblank_core::jogar::{env_bruto, ini_desejado};
use vblank_core::padroes;
use vblank_core::perfis::Perfis;
use vblank_core::personalizado::{self, Escolhas, Hardware};
use vblank_core::sistema::{fsr4_disponivel, Cpu, AMD, INTEL, NVIDIA};

struct Pc {
    nome: &'static str,
    fab: u32,
    placa: &'static str,
    integrada: bool,
    dxr: u32,
    vram: u64,
    cpu: &'static str,
    cpu_fab: &'static str,
}

const PCS: &[Pc] = &[
    Pc { nome: "RTX 3060 12 GB", fab: NVIDIA, placa: "NVIDIA GeForce RTX 3060", integrada: false, dxr: 11, vram: 12288, cpu: "AMD Ryzen 5 5600", cpu_fab: "amd" },
    Pc { nome: "RTX 4060", fab: NVIDIA, placa: "NVIDIA GeForce RTX 4060", integrada: false, dxr: 11, vram: 8188, cpu: "Intel Core i5-12400F", cpu_fab: "intel" },
    Pc { nome: "RTX 5070", fab: NVIDIA, placa: "NVIDIA GeForce RTX 5070", integrada: false, dxr: 11, vram: 12227, cpu: "AMD Ryzen 7 9800X3D", cpu_fab: "amd" },
    Pc { nome: "GTX 1060", fab: NVIDIA, placa: "NVIDIA GeForce GTX 1060 6GB", integrada: false, dxr: 0, vram: 6144, cpu: "Intel Core i7-7700", cpu_fab: "intel" },
    Pc { nome: "RX 580", fab: AMD, placa: "AMD Radeon RX 580 Series", integrada: false, dxr: 0, vram: 8192, cpu: "AMD Ryzen 5 2600", cpu_fab: "amd" },
    Pc { nome: "RX 6600M (notebook)", fab: AMD, placa: "AMD Radeon RX 6600M", integrada: false, dxr: 11, vram: 8176, cpu: "AMD Ryzen 7 6800H", cpu_fab: "amd" },
    Pc { nome: "RX 7900 XTX", fab: AMD, placa: "AMD Radeon RX 7900 XTX", integrada: false, dxr: 11, vram: 24560, cpu: "Intel Core i9-13900K", cpu_fab: "intel" },
    Pc { nome: "RX 9070", fab: AMD, placa: "AMD Radeon RX 9070", integrada: false, dxr: 11, vram: 16304, cpu: "AMD Ryzen 7 7800X3D", cpu_fab: "amd" },
    Pc { nome: "Arc B580", fab: INTEL, placa: "Intel(R) Arc(TM) B580 Graphics", integrada: false, dxr: 11, vram: 12288, cpu: "Intel Core i5-13400F", cpu_fab: "intel" },
    Pc { nome: "Notebook híbrido Intel + RTX 4060 (o jogo usa a RTX)", fab: NVIDIA, placa: "NVIDIA GeForce RTX 4060 Laptop GPU", integrada: false, dxr: 11, vram: 8188, cpu: "13th Gen Intel Core i7-13700H", cpu_fab: "intel" },
    Pc { nome: "Notebook híbrido Ryzen + RTX 3050 (o jogo usa a RTX)", fab: NVIDIA, placa: "NVIDIA GeForce RTX 3050 Laptop GPU", integrada: false, dxr: 11, vram: 4096, cpu: "AMD Ryzen 7 5800H", cpu_fab: "amd" },
    Pc { nome: "Ryzen com integrada 780M", fab: AMD, placa: "AMD Radeon 780M Graphics", integrada: true, dxr: 11, vram: 512, cpu: "AMD Ryzen 7 7840U", cpu_fab: "amd" },
    Pc { nome: "Intel Iris Xe integrada", fab: INTEL, placa: "Intel(R) Iris(R) Xe Graphics", integrada: true, dxr: 0, vram: 128, cpu: "11th Gen Intel Core i5-1135G7", cpu_fab: "intel" },
    Pc { nome: "PC de testes: Xeon + RX 6600 XT", fab: AMD, placa: "AMD Radeon RX 6600 XT", integrada: false, dxr: 11, vram: 8176, cpu: "Intel Xeon E5-2680 v4", cpu_fab: "intel" },
    Pc { nome: "Placa desconhecida", fab: 0x1234, placa: "Placa Misteriosa", integrada: false, dxr: 0, vram: 0, cpu: "Intel Core i5", cpu_fab: "intel" },
    Pc { nome: "Ryzen 5 5500 + RTX 3060 12 GB", fab: NVIDIA, placa: "NVIDIA GeForce RTX 3060", integrada: false, dxr: 11, vram: 12288, cpu: "AMD Ryzen 5 5500", cpu_fab: "amd" },
    Pc { nome: "RTX 4070 12 GB", fab: NVIDIA, placa: "NVIDIA GeForce RTX 4070", integrada: false, dxr: 11, vram: 12282, cpu: "Intel Core i5-13600K", cpu_fab: "intel" },
    Pc { nome: "RTX 3070 8 GB", fab: NVIDIA, placa: "NVIDIA GeForce RTX 3070", integrada: false, dxr: 11, vram: 8192, cpu: "AMD Ryzen 7 5700X", cpu_fab: "amd" },
    Pc { nome: "RX 6600", fab: AMD, placa: "AMD Radeon RX 6600", integrada: false, dxr: 11, vram: 8176, cpu: "AMD Ryzen 5 5600", cpu_fab: "amd" },
];

fn hw(p: &Pc, dlss: bool) -> Hardware {
    Hardware { fabricante: p.fab, nome: p.placa.into(), fsr4: fsr4_disponivel(p.fab, p.placa), integrada: p.integrada, sem_rt: p.dxr == 0, dlss_upscaler: dlss, dlss_fg: dlss, vram_mb: p.vram, extras: true }
}

fn perfis() -> Perfis {
    Perfis::de_texto(include_str!("../../dados/perfis.json")).unwrap()
}

/// O que cada perfil manda a esta placa: (ambiente que o larp recebe, linhas do settings.ini).
fn conjuntos(p: &Pc, dlss: bool, esc: Option<&Escolhas>) -> Vec<(String, BTreeMap<String, String>, BTreeMap<String, String>)> {
    let h = hw(p, dlss);
    let pf = perfis();
    let mut v = vec![];
    for id in ["fiel", "leve"] {
        let bruto = env_bruto(id, h.fsr4, Some(&h), &pf, None).unwrap();
        let (env, _) = f10::dividir(&bruto);
        let ini = ini_desejado(id, h.fsr4, Some(&h), &pf, None, &BTreeMap::new()).unwrap();
        v.push((id.to_string(), env, ini));
    }
    let e = esc.cloned().map(|e| personalizado::normalizar(&h, &e)).unwrap_or_else(|| Escolhas::padrao("leve"));
    let a = personalizado::aplicar(&pf, &h, &e).unwrap();
    let (env, _) = f10::dividir(&a.env);
    let ini = ini_desejado("personalizado", h.fsr4, Some(&h), &pf, Some(&a), &BTreeMap::new()).unwrap();
    v.push(("personalizado".into(), env, ini));
    v
}

fn confere(p: &Pc, dlss: bool, id: &str, env: &BTreeMap<String, String>, ini: &BTreeMap<String, String>) {
    let h = hw(p, dlss);
    let onde = format!("{} ({}, dlss {dlss})", p.nome, id);
    // nada com linha no F10 sai no ambiente
    for v in f10::variaveis_com_linha() {
        assert!(!env.contains_key(v), "{onde}: {v} no ambiente");
    }
    // a geração de quadros nunca vai no ambiente, e nunca liga sozinha nos perfis prontos
    assert!(!env.contains_key("LARP_FRAME_GENERATION"), "{onde}");
    if id != "personalizado" {
        assert!(ini.get("frame_generation").is_none(), "{onde}: frame generation tem de nascer desligada");
    }
    // o relatório de falhas do driver nunca vai por padrão
    assert!(!env.contains_key("LARP_D3D12_DRED"), "{onde}: DRED por padrão");
    // otimizações do motor: as seis LARP_OPT_* em toda placa; HEAP_DEDUP e COPY_RUNS_ORDERED só em AMD
    for v in padroes::OTIMIZACOES_MOTOR {
        assert_eq!(env.get(v).map(String::as_str), Some("1"), "{onde}: {v}");
    }
    for v in padroes::OTIMIZACOES_SO_AMD {
        assert_eq!(env.contains_key(v), h.fabricante == AMD, "{onde}: {v} (fabricante {})", h.fabricante);
    }
    assert!(!env.contains_key("LARP_TRAINER"), "{onde}: LARP_TRAINER não é nosso");
    // nunca XeSS, nunca DLL de terceiros
    assert!(!env.values().chain(ini.values()).any(|x| x.to_lowercase().contains("xess")), "{onde}");
    assert!(!env.contains_key("LARP_MFG_UNLOCKER_DLL"), "{onde}");
    // DLSS só em placa RTX com o arquivo
    let dlss_no_ini = ini.get("upscaler").map(String::as_str) == Some("dlss");
    assert_eq!(dlss_no_ini, h.rtx() && dlss, "{onde}: upscaler {:?}", ini.get("upscaler"));
    // sem DLSS: FSR; FSR 4 só onde a placa tem
    if !dlss_no_ini {
        assert_eq!(ini.get("upscaler").map(String::as_str), Some("fsr"), "{onde}");
        let versao = env.get("LARP_FSR_VERSION").map(String::as_str);
        assert_eq!(versao == Some("3"), !h.fsr4, "{onde}: FSR {versao:?} e fsr4={}", h.fsr4);
    }
    // Reflex só NVIDIA, Anti-Lag 2 só AMD, desbloqueio só RTX 40 e 50 com o arquivo
    if ini.get("reflex").is_some_and(|r| r != "default") {
        assert!(h.nvidia(), "{onde}");
    }
    if ini.get("antilag2").is_some_and(|r| r != "default") {
        assert!(h.amd(), "{onde}");
    }
    if env.get("LARP_MFG_UNLOCKER").is_some() {
        assert!(h.aceita_desbloqueio() && dlss, "{onde}: desbloqueio fora de RTX 40/50");
    }
    // ray tracing nunca desligado inteiro
    assert!(env.get("LARP_RAY_TRACING").map_or(true, |v| v == "lite"), "{onde}");
    // frame rate e escala vão para o ini com os mesmos textos do menu
    assert_eq!(ini.get("frame_rate").map(String::as_str), Some("30"), "{onde}");
}

#[test]
fn cada_pc_simulado_recebe_o_conjunto_certo_e_nenhuma_combinacao_proibida() {
    assert!(PCS.len() >= 19);
    for p in PCS {
        for dlss in [true, false] {
            for (id, env, ini) in conjuntos(p, dlss, None) {
                confere(p, dlss, &id, &env, &ini);
            }
        }
    }
}

#[test]
fn a_amd_do_pc_de_medicao_fica_igual_ao_que_ja_medimos() {
    // AMD com FSR 4: LARP_UPSCALER=fsr (no ini), LARP_FSR_VERSION=4 no ambiente, como o perfis.json sempre mandou
    let p = PCS.iter().find(|p| p.nome.contains("RX 7900")).unwrap();
    for (id, env, ini) in conjuntos(p, false, None) {
        assert_eq!(env.get("LARP_FSR_VERSION").map(String::as_str), Some("4"), "{id}");
        assert_eq!(ini.get("upscaler").map(String::as_str), Some("fsr"), "{id}");
        if id != "personalizado" {
            assert_eq!(ini.get("frame_generator").map(String::as_str), Some("fsr"), "{id}: Fiel e Leve seguem com o gerador FSR");
        }
    }
}

#[test]
fn processador_nao_muda_nada_sozinho() {
    // as correções do larp para Intel (clzero, monitorx/mwaitx, SSE4a) se aplicam no primeiro #UD: valem para qualquer
    // processador e não dependem do que o launcher escolhe
    let pf = perfis();
    for id in ["fiel", "leve"] {
        let (env, _) = f10::dividir(&pf.env_de(id, true).unwrap());
        for k in ["LARP_CLZERO_PATCH", "LARP_MWAITX_PATCH", "LARP_SSE4A_PATCH", "LARP_CLZERO_PTR_LOOP"] {
            assert_eq!(env.get(k).map(String::as_str), Some("1"), "{id} {k}");
        }
    }
    for p in PCS {
        let c = Cpu { nome: p.cpu.into(), fabricante: p.cpu_fab.into() };
        let d = padroes::detectado(&hw(p, true), &c, 0, None, "");
        assert_eq!(d.selo_cpu, p.cpu_fab == "amd", "{}: só o Ryzen leva o selo de processador", p.nome);
    }
}

#[test]
fn selos_de_nao_testado() {
    for p in PCS {
        let h = hw(p, true);
        let c = Cpu { nome: p.cpu.into(), fabricante: p.cpu_fab.into() };
        let d = padroes::detectado(&h, &c, 0, None, "");
        let testamos = p.placa == "NVIDIA GeForce RTX 4060 Laptop GPU"; // passou pelo nosso notebook (ui/testados.json)
        let quer = (h.nvidia() && !testamos) || p.placa.contains("Arc") || p.nome.contains("desconhecida");
        assert_eq!(d.selo_placa, quer, "{}", p.nome);
    }
}

#[test]
fn personalizado_no_maximo_continua_valido_em_todas_as_placas() {
    // a pessoa liga tudo o que dá: o que a placa não aceita volta ao automático e o resto nunca quebra regra
    for p in PCS {
        for dlss in [true, false] {
            let h = hw(p, dlss);
            let mut e = Escolhas::padrao("fiel");
            e.upscaler = "dlss".into();
            e.fg = "4x".into();
            e.gerador = "dlss".into();
            e.reflex = "boost".into();
            e.antilag2 = "on".into();
            e.mfg = true;
            e.rt = false;
            e.fps = "60".into();
            let n = personalizado::normalizar(&h, &e);
            assert!(personalizado::problema(&h, &n).is_none(), "{}: {:?}", p.nome, personalizado::problema(&h, &n));
            for (id, env, ini) in conjuntos(p, dlss, Some(&e)) {
                if id == "personalizado" {
                    confere_personalizado(p, dlss, &env, &ini);
                }
            }
        }
    }
}

fn confere_personalizado(p: &Pc, dlss: bool, env: &BTreeMap<String, String>, ini: &BTreeMap<String, String>) {
    let h = hw(p, dlss);
    let onde = format!("{} personalizado no máximo", p.nome);
    for v in f10::variaveis_com_linha() {
        assert!(!env.contains_key(v), "{onde}: {v}");
    }
    if env.contains_key("LARP_MFG_UNLOCKER") {
        assert!(h.aceita_desbloqueio() && dlss, "{onde}");
    }
    // de 3x a 6x o gerador nunca é o FSR
    let fg = ini.get("frame_generation").map(String::as_str).unwrap_or("off");
    if matches!(fg, "3x" | "4x" | "5x" | "6x") {
        assert_ne!(ini.get("frame_generator").map(String::as_str), Some("fsr"), "{onde}");
        assert_ne!(ini.get("upscaler").map(String::as_str), Some("off"), "{onde}");
    }
    if ini.get("reflex").is_some_and(|r| r != "default") {
        assert!(h.nvidia(), "{onde}");
    }
    if ini.get("antilag2").is_some_and(|r| r != "default") {
        assert!(h.amd(), "{onde}");
    }
}

#[test]
fn o_primeiro_pc_imprime_o_ambiente_e_o_ini_exatos() {
    // `cargo test -p vblank-core --test pcs_simulados imprime -- --nocapture`: o que sai para Ryzen 5 5500 + RTX 3060 12 GB
    let p = &PCS.iter().find(|p| p.nome.starts_with("Ryzen 5 5500")).unwrap();
    for dlss in [true, false] {
        println!("=== {} (arquivos da NVIDIA na build: {dlss}) ===", p.nome);
        for (id, env, ini) in conjuntos(p, dlss, None) {
            println!("--- perfil {id}: ambiente ---");
            for (k, v) in &env { println!("{k}={v}"); }
            println!("--- perfil {id}: settings.ini ---");
            for (k, v) in &ini { println!("{k} = {v}"); }
        }
    }
}

#[test]
fn series_x_sem_memoria_sobrando_avisa_e_nao_liga_nada_sozinho() {
    for p in PCS {
        let h = hw(p, true);
        let mut e = Escolhas::padrao("leve");
        e.console = "series-x".into();
        let painel = personalizado::painel(&h, &personalizado::normalizar(&h, &e));
        let quer = p.vram == 0 || p.vram < 15 * 1024 + 512;
        assert_eq!(painel.avisos.contains(&"pers.aviso.series_x"), quer, "{} ({} MB)", p.nome, p.vram);
        let a = personalizado::aplicar(&perfis(), &h, &personalizado::normalizar(&h, &e)).unwrap();
        assert!(!a.env.contains_key("LARP_ALIAS_SHARE"), "{}: LARP_ALIAS_SHARE não pode ir sozinho", p.nome);
    }
}

#[test]
fn chave_do_motor_desligada_tira_as_oito_em_toda_placa() {
    let pf = perfis();
    for p in PCS {
        let mut h = hw(p, true);
        h.extras = false;
        for id in ["fiel", "leve"] {
            let env = padroes::env_base(&pf, id, &h).unwrap();
            for v in padroes::OTIMIZACOES_MOTOR.iter().chain(padroes::OTIMIZACOES_SO_AMD.iter()) {
                assert!(!env.contains_key(*v), "{} {id}: {v} com a chave desligada", p.nome);
            }
        }
    }
}

#[test]
fn fechar_a_janela_ou_matar_o_processo_so_liga_o_dred_uma_vez() {
    use vblank_core::jogar::dred_depois;
    // matar pelo Gerenciador de Tarefas ou taskkill /F sai com 1, uma queda do jogo com 0xC0000005, o fechamento normal com 0
    for codigo in [1, -1, 0xC000_0005u32 as i32, 3] {
        assert!(dred_depois(codigo), "{codigo}");
    }
    assert!(!dred_depois(0));
    // uma sessão seguinte que termina bem desliga de novo: o efeito é só uma abertura com DRED
    let mut dred = dred_depois(1);
    assert!(dred);
    dred = dred_depois(0);
    assert!(!dred);
}

// ---- a lista do F10 vem do mesmo commit do larp e cobre tudo o que o launcher grava -------------------------------

fn json_de(rel: &str) -> serde_json::Value {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(rel);
    serde_json::from_slice(&std::fs::read(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))).unwrap()
}

/// chave -> valores aceitos (vazio = a linha é da parte rápida da tela, os valores têm teste próprio)
fn lista_do_f10() -> BTreeMap<String, Vec<String>> {
    let a = json_de("ui/f10-avancadas.json");
    let mut m = BTreeMap::new();
    for g in a["grupos"].as_array().unwrap() {
        for s in g["secoes"].as_array().unwrap() {
            for l in s["linhas"].as_array().unwrap() {
                let v = l["valores"].as_array().unwrap().iter().map(|x| x["id"].as_str().unwrap().to_string()).collect();
                m.insert(l["chave"].as_str().unwrap().to_string(), v);
            }
        }
    }
    for f in a["fora"].as_array().unwrap() {
        // as de fora existem no larp (a tela rápida, ou outra linha que cobre a mesma coisa): só a chave é conferida
        if f["motivo"].as_str().unwrap().contains("parte rápida") || f["chave"] == "display_mode" {
            m.entry(f["chave"].as_str().unwrap().to_string()).or_default();
        }
    }
    m
}

#[test]
fn a_lista_avancada_e_as_linhas_do_f10_saem_do_mesmo_commit_do_larp() {
    let a = json_de("ui/f10-avancadas.json")["commit"].as_str().unwrap_or("").to_string();
    let l = json_de("dados/f10-linhas-larp.json")["commit"].as_str().unwrap_or("").to_string();
    assert!(a.len() == 40 && a.bytes().all(|c| c.is_ascii_hexdigit()), "commit da lista avançada: {a:?}");
    assert_eq!(a, l, "ui/f10-avancadas.json e dados/f10-linhas-larp.json vieram de commits diferentes: regerar os dois da mesma árvore");
}

#[test]
fn toda_chave_e_valor_que_o_launcher_pode_gravar_no_settings_ini_existe_na_lista() {
    let lista = lista_do_f10();
    let confere_par = |onde: &str, k: &str, v: &str| {
        let k = k.strip_prefix(f10::MENU).unwrap_or(k); // linhas do menu_style.ini
        let vals = lista.get(k).unwrap_or_else(|| panic!("{onde}: a chave `{k}` não existe na lista do F10 do larp"));
        if !vals.is_empty() {
            assert!(vals.iter().any(|x| x.eq_ignore_ascii_case(v)), "{onde}: `{k} = {v}` não é valor da linha ({vals:?})");
        }
    };
    // 1. a tabela de conversão (tudo o que `dividir` pode escrever)
    for l in &f10::mapa().mapa {
        for v in l.valores.iter().chain(l.converter.values()) {
            confere_par("f10-env.json", &l.chave, v);
        }
        assert!(lista.contains_key(l.chave.strip_prefix(f10::MENU).unwrap_or(&l.chave)), "f10-env.json: `{}` sem linha na lista", l.chave);
    }
    // 2. o que cada perfil grava em cada PC simulado
    for p in PCS {
        for dlss in [true, false] {
            let mut e = Escolhas::padrao("fiel");
            (e.upscaler, e.fg, e.gerador, e.reflex, e.antilag2, e.fps) = ("dlss".into(), "4x".into(), "dlss".into(), "boost".into(), "on".into(), "60".into());
            for esc in [None, Some(&e)] {
                for (id, _, ini) in conjuntos(p, dlss, esc) {
                    for (k, v) in &ini {
                        confere_par(&format!("{} / {id}", p.nome), k, v);
                    }
                }
            }
        }
    }
}
