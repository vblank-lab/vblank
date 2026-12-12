//! Valida um dump real (ou um espelho dele com os mesmos nomes e tamanhos e o exe verdadeiro).
//! Fora da bateria normal: `VBLANK_DUMP_REAL=<pasta> cargo test -p vblank-core --test dump_real -- --ignored --nocapture`

use vblank_core::dump::{self, Requisitos};

#[test]
#[ignore]
fn dump_real_e_aceito() {
    let pasta = std::env::var("VBLANK_DUMP_REAL").expect("defina VBLANK_DUMP_REAL");
    let req = Requisitos::padrao();
    let achado = dump::localizar(std::path::Path::new(&pasta), &req);
    println!("localizar: {achado:?}");
    let r = dump::avaliar(Some(std::path::Path::new(&pasta)), &req, true).unwrap();
    println!("{r:#?}");
    assert!(r.encontrado, "não achou o dump");
    assert!(r.faltando.is_empty(), "faltando: {:?}", r.faltando);
    assert!(r.incompletos.is_empty(), "incompletos: {:?}", r.incompletos);
    assert!(r.links_fora.is_empty(), "links para fora: {:?}", r.links_fora);
    assert!(r.completo());
    assert_eq!(r.exe_conhecido, Some(true), "exe diferente do testado");
}
