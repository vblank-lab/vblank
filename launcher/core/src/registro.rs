//! O registro do launcher (`logs\launcher.log`) e o resumo de cada abertura do jogo.
//!
//! - `Limpador` tira o que identifica a pessoa (conta do Windows, nome do PC, e-mail) ANTES de qualquer linha ir para o
//!   disco ou para a tela: quem copia o registro para pedir ajuda não entrega nada seu.
//! - `Arquivo` nunca perde linha (o que veio antes de a pasta existir é gravado quando ela passa a existir) e não cresce
//!   para sempre (passou de `MAXIMO`, vira `launcher.anterior.log`).
//! - `Resumo` lê o log do jogo e diz o que importa: tempo dos shaders dito e real, FPS, erros.

use serde::Serialize;
use std::collections::BTreeMap;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

/// Tamanho em que o registro troca de arquivo.
pub const MAXIMO: u64 = 1 << 20;
/// Logs do jogo guardados (os mais novos).
pub const LOGS_DO_JOGO: usize = 20;

// ------------------------------------------------------------------ limpeza

/// Palavras que são nome de conta padrão do Windows ou comuns demais: trocá-las estragaria o texto sem proteger ninguém.
const COMUNS: [&str; 12] = ["user", "usuario", "usuário", "admin", "administrator", "administrador", "guest", "default", "public", "system", "windows", "game"];

#[derive(Debug, Clone, Default)]
pub struct Limpador {
    /// (o que procurar, sem diferença de maiúscula; o que pôr no lugar)
    nomes: Vec<(String, &'static str)>,
}

impl Limpador {
    pub fn novo(usuario: &str, pc: &str) -> Self {
        let mut nomes = vec![];
        for (n, por) in [(usuario, "<conta>"), (pc, "<pc>")] {
            let n = n.trim().to_lowercase();
            if n.chars().count() >= 3 && !COMUNS.contains(&n.as_str()) {
                nomes.push((n, por));
            }
        }
        Limpador { nomes }
    }

    /// Com os nomes deste PC: a conta, a pasta dela (que pode ter outro nome) e o computador.
    pub fn deste_pc() -> Self {
        let v = |n: &str| std::env::var(n).unwrap_or_default();
        let mut l = Self::novo(&v("USERNAME"), &v("COMPUTERNAME"));
        let pasta = PathBuf::from(v("USERPROFILE")).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        for n in Self::novo(&pasta, "").nomes {
            if !l.nomes.contains(&n) {
                l.nomes.push(n);
            }
        }
        // o nome mais comprido primeiro: "Ana Maria" antes de "Ana"
        l.nomes.sort_by_key(|(n, _)| std::cmp::Reverse(n.len()));
        l
    }

    pub fn limpar(&self, texto: &str) -> String {
        // o e-mail antes do nome: senão "fulana@x.com" viraria "<conta>@x.com"
        let mut t = sem_pastas_de_conta(&sem_email(texto));
        for (n, por) in &self.nomes {
            t = trocar_palavra(&t, n, por);
        }
        t
    }
}

fn e_barra(c: char) -> bool {
    c == '\\' || c == '/'
}

/// `C:\Users\Fulano de Tal\x` vira `C:\Users\<conta>\x`, com qualquer barra (dobrada também), de qualquer conta.
fn sem_pastas_de_conta(t: &str) -> String {
    let c: Vec<char> = t.chars().collect();
    let mut s = String::with_capacity(t.len());
    let mut i = 0;
    while i < c.len() {
        let aqui = ["users", "usuarios", "usuários", "documents and settings"].iter().find_map(|p| {
            let p: Vec<char> = p.chars().collect();
            let f = i + p.len();
            let casa = i > 0 && e_barra(c[i - 1]) && f < c.len() && e_barra(c[f]) && c[i..f].iter().zip(&p).all(|(a, b)| a.to_lowercase().eq(b.to_lowercase()));
            casa.then_some(f)
        });
        let Some(mut j) = aqui else {
            s.push(c[i]);
            i += 1;
            continue;
        };
        while j < c.len() && e_barra(c[j]) {
            j += 1;
        }
        s.extend(&c[i..j]);
        // o nome vai até a próxima barra; sem barra depois, até o fim do que pode ser nome
        let fim = (j..c.len()).find(|&k| e_barra(c[k]) || "\"'<>|:*?\n\r\t,;)]}".contains(c[k])).unwrap_or(c.len());
        let nome: String = c[j..fim].iter().collect();
        if nome.is_empty() || nome.eq_ignore_ascii_case("public") {
            s.push_str(&nome);
        } else {
            s.push_str("<conta>");
        }
        i = fim;
    }
    s
}

/// Troca `nome` (em minúsculas) só quando é palavra inteira: "ana" não mexe em "banana".
fn trocar_palavra(t: &str, nome: &str, por: &str) -> String {
    let c: Vec<char> = t.chars().collect();
    let n: Vec<char> = nome.chars().collect();
    let letra = |k: usize| c.get(k).is_some_and(|x| x.is_alphanumeric());
    let mut s = String::with_capacity(t.len());
    let mut i = 0;
    while i < c.len() {
        let f = i + n.len();
        let casa = f <= c.len() && c[i..f].iter().zip(&n).all(|(a, b)| a.to_lowercase().eq(std::iter::once(*b)));
        if casa && !(i > 0 && letra(i - 1)) && !letra(f) {
            s.push_str(por);
            i = f;
        } else {
            s.push(c[i]);
            i += 1;
        }
    }
    s
}

fn sem_email(t: &str) -> String {
    let de_nome = |c: char| c.is_alphanumeric() || "._%+-".contains(c);
    let c: Vec<char> = t.chars().collect();
    let mut s = String::with_capacity(t.len());
    let mut i = 0;
    while i < c.len() {
        if de_nome(c[i]) && (i == 0 || !de_nome(c[i - 1])) {
            let a = (i..c.len()).find(|&k| !de_nome(c[k])).unwrap_or(c.len());
            if c.get(a) == Some(&'@') {
                let f = (a + 1..c.len()).find(|&k| !(c[k].is_alphanumeric() || c[k] == '.' || c[k] == '-')).unwrap_or(c.len());
                if c[a + 1..f].iter().skip(1).any(|x| *x == '.') {
                    s.push_str("<e-mail>");
                    i = f;
                    continue;
                }
            }
        }
        s.push(c[i]);
        i += 1;
    }
    s
}

// ------------------------------------------------------------------ arquivo

/// As linhas do registro que ainda não foram para o disco, e onde elas vão.
#[derive(Debug, Default)]
pub struct Arquivo {
    pendentes: Vec<String>,
}

impl Arquivo {
    /// Guarda a linha; grava tudo o que faltava se a pasta já existe. Nunca falha: sem disco, a linha espera.
    pub fn gravar(&mut self, pasta: Option<&Path>, linha: String) {
        self.pendentes.push(linha);
        if self.pendentes.len() > 500 {
            self.pendentes.remove(0);
        }
        let Some(pasta) = pasta else { return };
        let arq = pasta.join("launcher.log");
        if std::fs::metadata(&arq).is_ok_and(|m| m.len() > MAXIMO) {
            // não deu para trocar (aberto em outro programa): segue no mesmo
            let _ = std::fs::rename(&arq, pasta.join("launcher.anterior.log"));
        }
        let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&arq) else { return };
        let texto = self.pendentes.iter().fold(String::new(), |s, l| s + l + "\r\n");
        if f.write_all(texto.as_bytes()).is_ok() {
            self.pendentes.clear();
        }
    }
}

/// Apaga os logs do jogo mais velhos que os `LOGS_DO_JOGO` mais novos. Só os nomes que o launcher cria.
pub fn podar(pasta: &Path) -> usize {
    let Ok(d) = std::fs::read_dir(pasta) else { return 0 };
    let nosso = |n: &str| n.ends_with(".log") && (n.starts_with("jogo-") || n.starts_with("aquecer-"));
    let mut v: Vec<_> = d
        .flatten()
        .filter(|e| nosso(&e.file_name().to_string_lossy()) && e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    v.sort_by(|a, b| b.cmp(a));
    v.iter().skip(LOGS_DO_JOGO).filter(|(_, p)| std::fs::remove_file(p).is_ok()).count()
}

// ------------------------------------------------------------------ resumo do jogo

/// O preparo dos shaders: o tempo que dissemos e o que foi.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Shaders {
    pub total: u64,
    pub feitos: u64,
    pub completo: bool,
    /// quanto levou de verdade, do primeiro ao último
    pub real_s: u64,
    /// o primeiro tempo que apareceu na tela, e quanto faltava de verdade naquela hora
    pub dito_s: Option<u64>,
    pub faltava_s: Option<u64>,
    /// maior erro do tempo dito enquanto faltava mais de 1 minuto, em % do que faltava
    pub pior_erro_pct: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Resumo {
    pub duracao_s: u64,
    pub placa: Option<String>,
    pub shaders: Option<Shaders>,
    /// só com o mundo na tela (o larp conta a cada 5 s); menus e telas de carga ficam de fora
    pub fps_medio: Option<f64>,
    /// o pior trecho de 5 s
    pub fps_pior: Option<f64>,
    pub amostras: u32,
    /// linhas de erro do jogo, sem repetir, com quantas vezes cada uma
    pub erros: Vec<(String, u32)>,
}

/// Menos desenhos por quadro que isto é menu ou tela de carga.
const MUNDO: u32 = 300;

/// Segundos do dia de "2026-12-13T14:27:12.6Z". A virada do dia é tratada em `ler`.
fn segundos(linha: &str) -> Option<f64> {
    let h = linha.split_whitespace().next()?.split_once('T')?.1.trim_end_matches('Z');
    let mut p = h.split(':');
    let (h, m, s): (f64, f64, f64) = (p.next()?.parse().ok()?, p.next()?.parse().ok()?, p.next()?.parse().ok()?);
    Some(h * 3600.0 + m * 60.0 + s)
}

/// O mesmo erro com números diferentes é um só: endereços e contagens viram "#".
fn sem_numeros(l: &str) -> String {
    let mut s = String::new();
    for p in l.split(' ') {
        let numero = p.chars().any(|c| c.is_ascii_digit()) && p.chars().filter(|c| c.is_ascii_hexdigit()).count() * 2 >= p.chars().count();
        s.push_str(if numero { "#" } else { p });
        s.push(' ');
    }
    s.trim_end().to_string()
}

impl Resumo {
    pub fn do_log(log: &Path) -> Self {
        let Ok(f) = std::fs::File::open(log) else { return Self::default() };
        let mut r = std::io::BufReader::new(f);
        let mut res = Resumo::default();
        let (mut inicio, mut antes, mut dia) = (None::<f64>, 0.0f64, 0.0f64);
        let mut passos: Vec<(f64, Option<u64>)> = vec![];
        let mut sh = Shaders::default();
        let (mut soma, mut erros) = (0.0, BTreeMap::<String, (String, u32)>::new());
        let mut b = Vec::new();
        while let Ok(n) = r.read_until(b'\n', &mut b) {
            if n == 0 {
                break;
            }
            // uma linha absurda não é para guardar nem para interpretar
            let linha = crate::jogar::sem_cores(&String::from_utf8_lossy(&b[..b.len().min(16 << 10)]));
            b.clear();
            let linha = linha.trim_end();
            let Some(t) = segundos(linha) else { continue };
            if inicio.is_some() && t + dia + 43_200.0 < antes {
                dia += 86_400.0;
            }
            let t = t + dia;
            let t0 = *inicio.get_or_insert(t);
            antes = t;
            res.duracao_s = (t - t0).max(0.0) as u64;
            if !sh.completo {
                match crate::jogar::passo_shaders(linha) {
                    Some(crate::jogar::PassoShaders::Montando { feito, total, resta, .. }) => {
                        (sh.feitos, sh.total) = (feito, total);
                        passos.push((t, resta));
                    }
                    Some(crate::jogar::PassoShaders::Fila { total }) => {
                        sh.total = total;
                        passos.push((t, None));
                    }
                    Some(crate::jogar::PassoShaders::Montados) => {
                        sh.completo = true;
                        sh.feitos = sh.feitos.max(sh.total);
                        passos.push((t, None));
                    }
                    _ => {}
                }
            }
            if let Some((fps, resto)) = linha.split_once(" fps, ") {
                let fps: Option<f64> = fps.rsplit(' ').next().and_then(|x| x.parse().ok());
                let des: Option<u32> = resto.split_once(" draws/frame").and_then(|(a, _)| a.rsplit(' ').next()?.parse().ok());
                if let (Some(fps), Some(d)) = (fps, des) {
                    if d >= MUNDO {
                        soma += fps;
                        res.amostras += 1;
                        res.fps_pior = Some(res.fps_pior.map_or(fps, |p| p.min(fps)));
                    }
                }
            }
            if linha.split_whitespace().nth(1) == Some("ERROR") || linha.contains("panicked at") {
                let corpo: String = linha.split_once(' ').map_or(linha, |x| x.1).trim().chars().take(300).collect();
                let e = erros.entry(sem_numeros(&corpo)).or_insert((corpo, 0));
                e.1 += 1;
            }
        }
        if res.amostras > 0 {
            res.fps_medio = Some((soma / f64::from(res.amostras) * 10.0).round() / 10.0);
        }
        res.erros = erros.into_values().collect();
        res.erros.sort_by(|a, b| b.1.cmp(&a.1));
        res.erros.truncate(15);
        res.placa = crate::jogar::placa_do_log(log);
        if let (Some(a), Some(z)) = (passos.first(), passos.last()) {
            sh.real_s = (z.0 - a.0).round() as u64;
            if sh.completo {
                let falta = |t: f64| z.0 - t;
                if let Some((t, d)) = passos.iter().find_map(|(t, d)| Some((*t, (*d)?))) {
                    (sh.dito_s, sh.faltava_s) = (Some(d), Some(falta(t).round() as u64));
                }
                sh.pior_erro_pct = passos
                    .iter()
                    .filter_map(|(t, d)| Some((falta(*t), (*d)? as f64)))
                    .filter(|(f, _)| *f > 60.0)
                    .map(|(f, d)| ((d - f).abs() / f * 100.0).round() as u64)
                    .max();
            }
            res.shaders = Some(sh);
        }
        res
    }

    /// Uma linha para a pessoa e para quem ajuda.
    pub fn linhas(&self) -> Vec<String> {
        let min = |s: u64| if s < 60 { format!("{s} s") } else { format!("{} min {:02} s", s / 60, s % 60) };
        let mut v = vec![format!("  durou {}", min(self.duracao_s))];
        if let Some(s) = &self.shaders {
            let mut l = format!("  shaders: {} de {} em {}", s.feitos, s.total, min(s.real_s));
            if let (Some(d), Some(f)) = (s.dito_s, s.faltava_s) {
                l += &format!("; o primeiro tempo dito foi {} e faltavam {}", min(d), min(f));
            }
            if let Some(p) = s.pior_erro_pct {
                l += &format!("; maior erro {p}%");
            }
            if !s.completo {
                l += "; parou no meio";
            }
            v.push(l);
        }
        if let (Some(m), Some(p)) = (self.fps_medio, self.fps_pior) {
            v.push(format!("  FPS no mundo: média {m}, pior trecho de 5 s {p} ({} medidas)", self.amostras));
        }
        v.extend(self.erros.iter().take(5).map(|(e, n)| format!("  erro do jogo ({n}x): {e}")));
        v
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn pasta(nome: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("vblank-registro-{nome}-{}", std::process::id()));
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn a_limpeza_tira_conta_pc_e_email() {
        let l = Limpador::novo("Fulana Silva", "PC-DA-FULANA");
        for (a, b) in [
            (r"C:\Users\Fulana Silva\AppData\x.log", r"C:\Users\<conta>\AppData\x.log"),
            (r#"{"p":"C:\\Users\\Outra Pessoa\\a"}"#, r#"{"p":"C:\\Users\\<conta>\\a"}"#),
            ("//srv/users/beto/x", "//srv/users/<conta>/x"),
            (r"C:\Users\beto", r"C:\Users\<conta>"),
            (r"C:\Users\Public\x", r"C:\Users\Public\x"),
            (r"D:\fulana silva\jogo em pc-da-fulana", r"D:\<conta>\jogo em <pc>"),
            ("fale com fulana.s+x@exemplo.com.br, ok", "fale com <e-mail>, ok"),
            ("shader 2@x 60 fps @ 1080p", "shader 2@x 60 fps @ 1080p"),
            ("NVIDIA GeForce RTX 4060 Laptop GPU", "NVIDIA GeForce RTX 4060 Laptop GPU"),
        ] {
            assert_eq!(l.limpar(a), b);
        }
        // palavra inteira; nomes comuns e curtos não estragam o texto
        assert_eq!(Limpador::novo("Ana", "").limpar("banana Ana ANA_1 ana"), "banana <conta> <conta>_1 <conta>");
        assert_eq!(Limpador::novo("user", "PC").limpar("user PC"), "user PC");
        // letra que muda de tamanho em minúscula não derruba a limpeza
        assert_eq!(Limpador::novo("İlker", "").limpar("olá İİİ ß C:\\Users\\İlker\\x"), "olá İİİ ß C:\\Users\\<conta>\\x");
    }

    #[test]
    fn o_registro_nao_perde_o_que_veio_antes_da_pasta_e_troca_de_arquivo() {
        let p = pasta("arquivo");
        let mut a = Arquivo::default();
        a.gravar(None, "um".into());
        a.gravar(Some(&p), "dois".into());
        assert_eq!(std::fs::read_to_string(p.join("launcher.log")).unwrap(), "um\r\ndois\r\n");
        std::fs::write(p.join("launcher.log"), vec![b'x'; MAXIMO as usize + 1]).unwrap();
        a.gravar(Some(&p), "tres".into());
        assert_eq!(std::fs::read_to_string(p.join("launcher.log")).unwrap(), "tres\r\n");
        assert!(std::fs::metadata(p.join("launcher.anterior.log")).unwrap().len() > MAXIMO);
        std::fs::remove_dir_all(p).unwrap();
    }

    #[test]
    fn a_poda_so_apaga_log_velho_do_jogo() {
        let p = pasta("poda");
        for i in 0..LOGS_DO_JOGO + 3 {
            let f = std::fs::File::create(p.join(format!("jogo-{i:03}.log"))).unwrap();
            f.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000 + i as u64)).unwrap();
        }
        for n in ["launcher.log", "meu.log", "jogo-x.txt"] {
            let f = std::fs::File::create(p.join(n)).unwrap();
            f.set_modified(std::time::UNIX_EPOCH).unwrap();
        }
        assert_eq!(podar(&p), 3);
        assert!(!p.join("jogo-002.log").exists() && p.join("jogo-003.log").exists());
        assert!(["launcher.log", "meu.log", "jogo-x.txt"].iter().all(|n| p.join(n).exists()));
        std::fs::remove_dir_all(p).unwrap();
    }

    #[test]
    fn o_resumo_compara_o_tempo_dito_com_o_real_e_conta_o_fps_do_mundo() {
        let p = pasta("resumo");
        let l = p.join("jogo-1.log");
        let t = |s: u32| format!("2026-12-13T{:02}:{:02}:{:02}.5Z", (86_300 + s) % 86_400 / 3600, (86_300 + s) % 3600 / 60, (86_300 + s) % 60);
        let mut x = String::new();
        // atravessa a meia-noite de propósito
        x += &format!("{}  INFO g: pipelines: creations in earlier runs are queued queued=1000\n", t(0));
        x += &format!("{}  INFO g: pipelines: being made made=10 of=1000 done_pct=1 eta_s=-1\n", t(5));
        x += &format!("{}  INFO g: pipelines: being made made=100 of=1000 done_pct=10 eta_s=270\n", t(20));
        x += &format!("\u{1b}[2m{}\u{1b}[0m \u{1b}[32m INFO\u{1b}[0m g: pipelines: being made made=500 of=1000 done_pct=50 eta_s=180\n", t(170));
        x += &format!("{}  INFO g: pipelines: being made made=990 of=1000 done_pct=99 eta_s=1\n", t(300));
        x += &format!("{}  INFO g: pipelines: every queued one is made, the title gets its input made=1000\n", t(320));
        for (s, fps, d) in [(330, "29.9", 11), (400, "60.0", 2500), (405, "41.0", 3100)] {
            x += &format!("{}  INFO g: {fps} fps, 33.3 ms/frame (0.1 ms preparing), {d} draws/frame; dropped\n", t(s));
        }
        x += &format!("{} ERROR g: region 0x1f2a lost 3\n{} ERROR g: region 0x77bc lost 9\n", t(410), t(411));
        std::fs::write(&l, &x).unwrap();
        let r = Resumo::do_log(&l);
        assert_eq!(r.duracao_s, 411);
        assert_eq!(r.shaders, Some(Shaders { total: 1000, feitos: 1000, completo: true, real_s: 320, dito_s: Some(270), faltava_s: Some(300), pior_erro_pct: Some(20) }));
        assert_eq!((r.fps_medio, r.fps_pior, r.amostras), (Some(50.5), Some(41.0), 2));
        assert_eq!((r.erros.len(), r.erros[0].1), (1, 2));
        assert_eq!(r.linhas().len(), 4);
        // fechou no meio: nada de tempo "real" comparado
        std::fs::write(&l, x.split_inclusive('\n').take(4).collect::<String>()).unwrap();
        let s = Resumo::do_log(&l).shaders.unwrap();
        assert!(!s.completo && s.dito_s.is_none() && s.pior_erro_pct.is_none());
        assert_eq!(Resumo::do_log(&p.join("nao-existe")), Resumo::default());
        std::fs::remove_dir_all(p).unwrap();
    }
}
