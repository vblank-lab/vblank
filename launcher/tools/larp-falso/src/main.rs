//! "larp.exe" de mentira para o teste ponta a ponta. Não roda jogo nenhum:
//! grava em `<LARP_DATA_DIR>/larp-falso-saida.txt` (ou `-aquecer.txt`, no aquecimento de shaders)
//! os argumentos e as variáveis LARP_/GELLHORN_.

use std::io::Write;

fn main() {
    let dir = std::env::var("LARP_DATA_DIR").unwrap_or_else(|_| ".".into());
    let mut linhas = vec!["[args]".to_string()];
    linhas.extend(std::env::args().skip(1));
    linhas.push("[env]".into());
    let mut env: Vec<(String, String)> = std::env::vars()
        .filter(|(k, _)| k.starts_with("LARP_") || k.starts_with("GELLHORN_"))
        .collect();
    env.sort();
    linhas.extend(env.into_iter().map(|(k, v)| format!("{k}={v}")));
    let aquecer = std::env::var("LARP_PRELOAD").as_deref() == Ok("1");
    let destino = std::path::Path::new(&dir).join(if aquecer { "larp-falso-aquecer.txt" } else { "larp-falso-saida.txt" });
    let mut f = std::fs::File::create(&destino).expect("criar saída");
    f.write_all(linhas.join("\n").as_bytes()).expect("gravar");
    // o teste pede um jogo que fecha com erro deixando este arquivo na pasta de saves
    if std::path::Path::new(&dir).join("larp-falso-falhar").exists() {
        eprintln!("\x1b[2m2026-12-12T04:00:00.000000Z\x1b[0m \x1b[31mERROR\x1b[0m \x1b[2mlarp_gpu::host\x1b[0m\x1b[2m:\x1b[0m the host device was lost");
        std::process::exit(3);
    }
    // a placa em que o "jogo" abriu, na linha do larp de verdade
    if let Ok(nome) = std::fs::read_to_string(std::path::Path::new(&dir).join("larp-falso-placa")) {
        eprintln!("\x1b[2m2026-12-12T04:00:00.000000Z\x1b[0m \x1b[32m INFO\x1b[0m \x1b[2mlarp_gpu::host\x1b[0m\x1b[2m:\x1b[0m host device: selected high-performance adapter \x1b[3madapter\x1b[0m\x1b[2m=\x1b[0m{} \x1b[3mvendor\x1b[0m\x1b[2m=\x1b[0m0x1002 \x1b[3mvram_mb\x1b[0m\x1b[2m=\x1b[0m512", nome.trim());
    }
    // o driver perdeu o cache: a linha do patch 405, com as cores do tracing
    if std::path::Path::new(&dir).join("larp-falso-frio").exists() {
        std::thread::spawn(|| {
            std::thread::sleep(std::time::Duration::from_secs(1));
            eprintln!("\x1b[2m2026-12-12T04:00:00.000000Z\x1b[0m \x1b[32m INFO\x1b[0m \x1b[2mlarp_gpu::pipeline::make::cold\x1b[0m\x1b[2m:\x1b[0m pipelines: whether the driver's own cache has the shaders of our blobs \x1b[3mcold\x1b[0m\x1b[2m=\x1b[0mtrue \x1b[3mmedian_driver_ms\x1b[0m\x1b[2m=\x1b[0m912.4");
        });
    }
    // ou um jogo com janela: "<segundos> <código de saída> [segundos montando shaders, com a contagem no log]
    // [segundos gravando o save, já sem janela]" (o jogo de verdade espera até 120 s por um save: patch 532)
    if let (false, Ok(t)) = (aquecer, std::fs::read_to_string(std::path::Path::new(&dir).join("larp-falso-janela"))) {
        let n: Vec<i32> = t.split_whitespace().filter_map(|n| n.parse().ok()).collect();
        if let Some(&s) = n.get(2).filter(|s| **s > 0) {
            std::thread::spawn(move || {
                let linha = |m: String| eprintln!("2026-12-12T04:00:00.000000Z  INFO larp_gpu::pipeline::make: {m}");
                linha("pipelines: those of the title's creations in earlier runs are queued listed=4000 queued=4000 ms=1425".into());
                for i in 1..=s * 2 {
                    std::thread::sleep(std::time::Duration::from_millis(500));
                    linha(format!("pipelines: being made made={} of=4000 done_pct={}", i * i * 4000 / (s * s * 4), i * 100 / (s * 2)));
                }
                linha("pipelines: every queued one is made, the title gets its input made=4000".into());
            });
        }
        janela::abrir(n[0] as u64, &std::path::Path::new(&dir).join("larp-falso-foco.txt"));
        if let Some(&s) = n.get(3) {
            let save = std::path::Path::new(&dir).join("larp-falso-save.txt");
            std::fs::write(&save, "gravando").expect("save");
            std::thread::sleep(std::time::Duration::from_secs(s as u64));
            std::fs::write(&save, "inteiro").expect("save");
        }
        std::process::exit(n[1]);
    }
    // ou um jogo que fica aberto um tempo
    if !aquecer && std::path::Path::new(&dir).join("larp-falso-demorar").exists() {
        std::thread::sleep(std::time::Duration::from_secs(20));
    }
    // aquecimento: escreve no log as mesmas linhas do larp de verdade (patch 379), no mesmo lugar (stderr)
    // e com as mesmas cores do tracing
    if aquecer {
        let linha = |msg: &str, campos: &[(&str, u64)]| {
            let c: String = campos.iter().map(|(n, v)| format!(" \x1b[3m{n}\x1b[0m\x1b[2m=\x1b[0m{v}")).collect();
            eprintln!("\x1b[2m2026-12-12T04:00:00.000000Z\x1b[0m \x1b[32m INFO\x1b[0m \x1b[2mlarp_gpu::pipeline::make\x1b[0m\x1b[2m:\x1b[0m {msg}{c}");
        };
        let total = 4000;
        // como na V124l: a contagem começa com a lista pela metade, e o total cresce
        linha("pipelines: being made", &[("made", 6), ("of", 6)]);
        linha("pipelines: being made", &[("made", 100), ("of", total - 500)]);
        linha("pipelines: those of the title's creations in earlier runs are queued", &[("listed", total), ("queued", total), ("ms", 1425)]);
        for i in 1..=20 {
            std::thread::sleep(std::time::Duration::from_millis(300));
            linha("pipelines: being made", &[("made", i * total / 20), ("of", total)]);
        }
        linha("pipelines: every queued one is made, the title gets its input", &[("made", total)]);
        std::thread::sleep(std::time::Duration::from_millis(400));
        linha("pipelines: preload done, leaving", &[("made", total), ("blobs_not_written", 0)]);
    }
    println!("larp-falso: gravei {}", destino.display());
}

/// Janela simples no lugar da do jogo. Anota em `foco` quando ganha (1) e perde (0) a frente, e se alguém mexe
/// no tamanho ou no lugar dela ("mexeram"): o launcher não pode fazer nenhum dos dois.
#[cfg(windows)]
mod janela {
    use std::ffi::c_void;
    use std::io::Write;
    use std::ptr::{null, null_mut};
    use std::time::{Duration, Instant};

    #[link(name = "user32")]
    unsafe extern "system" {
        fn CreateWindowExA(ex: u32, classe: *const u8, nome: *const u8, estilo: u32, x: i32, y: i32, l: i32, a: i32, pai: *mut c_void, menu: *mut c_void, inst: *mut c_void, p: *const c_void) -> *mut c_void;
        fn PeekMessageA(m: *mut [usize; 8], h: *mut c_void, a: u32, b: u32, r: u32) -> i32;
        fn DispatchMessageA(m: *const [usize; 8]) -> isize;
        fn DestroyWindow(h: *mut c_void) -> i32;
        fn GetForegroundWindow() -> *mut c_void;
        fn SetForegroundWindow(h: *mut c_void) -> i32;
        fn GetWindowRect(h: *mut c_void, r: *mut [i32; 4]) -> i32;
    }

    pub fn abrir(segundos: u64, foco: &std::path::Path) {
        let mut f = std::fs::File::create(foco).expect("foco");
        let inicio = Instant::now();
        unsafe {
            // WS_OVERLAPPEDWINDOW | WS_VISIBLE
            let h = CreateWindowExA(0, c"STATIC".as_ptr().cast(), c"larp-falso".as_ptr().cast(), 0x10CF_0000, 200, 200, 800, 500, null_mut(), null_mut(), null_mut(), null());
            SetForegroundWindow(h);
            let (mut m, mut r0, mut r, mut antes) = ([0usize; 8], [0; 4], [0; 4], false);
            GetWindowRect(h, &mut r0);
            while inicio.elapsed() < Duration::from_secs(segundos) {
                while PeekMessageA(&mut m, null_mut(), 0, 0, 1) != 0 {
                    DispatchMessageA(&m);
                }
                let agora = GetForegroundWindow() == h;
                if agora != antes {
                    let _ = writeln!(f, "{} {}", inicio.elapsed().as_millis(), agora as u8);
                    antes = agora;
                }
                GetWindowRect(h, &mut r);
                if r != r0 {
                    let _ = writeln!(f, "{} mexeram", inicio.elapsed().as_millis());
                    r0 = r;
                }
                std::thread::sleep(Duration::from_millis(15));
            }
            DestroyWindow(h);
        }
    }
}
