// Abre uma página no motor do ramo motor-rust (repo navegador-motor-medida) sem janela, mede e grava um SVG do que ele pintaria.
// Uso: ver <endereço> <saída.svg> [segundos de espera]
use motor_core::*;
fn main() {
    let u = std::env::args().nth(1).unwrap();
    let seg: u64 = std::env::args().nth(3).and_then(|s| s.parse().ok()).unwrap_or(3);
    let t = std::time::Instant::now();
    let mut p = match Pagina::carregar(&u, 1366.0, 700.0, None, None) { Ok(p) => p, Err(e) => return println!("ERRO {e}") };
    println!("carregou em {:.1} s", t.elapsed().as_secs_f32());
    let ini = std::time::Instant::now();
    while ini.elapsed().as_secs() < seg { p.executar_timers(); std::thread::sleep(std::time::Duration::from_millis(20)); }
    let l = std::time::Instant::now();
    p.atualizar_layout_sintetico();
    println!("layout {:.2} s, titulo {:?}, altura {}", l.elapsed().as_secs_f32(), p.titulo().len(), p.layout.altura_documento);
    println!("{}", std::fs::read_to_string("/proc/self/status").unwrap().lines().filter(|l| l.starts_with("VmHWM") || l.starts_with("VmRSS")).collect::<Vec<_>>().join(" "));
    println!("acoes {}", p.drenar_acoes().iter().map(|a| format!("{a:?}").chars().take(300).collect::<String>()).collect::<Vec<_>>().join("\n"));
    let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;");
    let c = |c: &css::Cor| format!("{c:?}");
    let mut s = String::from("<svg xmlns='http://www.w3.org/2000/svg' width='1366' height='700' style='background:#fff'>");
    let dl = p.display_list();
    println!("comandos {}", dl.len());
    if let Some(ComandoPintura::Texto { fonte, cor, .. }) = dl.iter().find(|x| matches!(x, ComandoPintura::Texto { .. })) { println!("{fonte:?} {}", c(cor)); }
    for d in &dl { match d {
        ComandoPintura::PreencherRetangulo { rect: r, cor } => s += &format!("<rect x='{}' y='{}' width='{}' height='{}' fill='{}'/>", r.x, r.y, r.w, r.h, hex(cor)),
        ComandoPintura::BordaRetangulo { rect: r, cor, largura } => if largura.iter().any(|x| *x > 0.0) { s += &format!("<rect x='{}' y='{}' width='{}' height='{}' fill='none' stroke='{}'/>", r.x, r.y, r.w, r.h, hex(&cor[0])) },
        ComandoPintura::Texto { rect: r, texto, cor, .. } => s += &format!("<text x='{}' y='{}' font-size='{}' font-family='sans-serif' fill='{}'>{}</text>", r.x, r.y + r.h * 0.78, r.h * 0.72, hex(cor), esc(texto)),
        ComandoPintura::Linha { x1, y1, x2, y2, cor } => s += &format!("<line x1='{x1}' y1='{y1}' x2='{x2}' y2='{y2}' stroke='{}'/>", hex(cor)),
        ComandoPintura::Imagem { rect: r, .. } => s += &format!("<rect x='{}' y='{}' width='{}' height='{}' fill='#ccd'/>", r.x, r.y, r.w, r.h),
        _ => {}
    } }
    s += "</svg>";
    std::fs::write(std::env::args().nth(2).unwrap(), s).unwrap();
}
fn hex(c: &css::Cor) -> String { format!("rgba({},{},{},{})", c.r, c.g, c.b, c.a as f32 / 255.0) }
