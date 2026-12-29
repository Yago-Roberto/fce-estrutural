//! Medição de desempenho para rodar no computador do serviço: `fce-cli medir` calcula e desenha o exemplo de cada módulo,
//! abre a `fce` (se estiver ao lado) para medir a abertura e escreve um texto curto. Não mede nada pela internet
//! e não grava nome de usuário, de computador nem caminho de arquivo.
use crate::{doc, formulario::Valores, modulos, render};
use std::time::Instant;

/// Tempos de um módulo, em ms: cálculo com relatório e, à parte, a montagem do desenho em imagem.
pub struct Tempo { pub id: &'static str, pub titulo: String, pub calculo: f64, pub desenho: f64, pub pior: f64, pub sem_desenho: Vec<char> }

fn ms(t: Instant) -> f64 { t.elapsed().as_secs_f64() * 1000.0 }
fn mediana(mut v: Vec<f64>) -> f64 { v.sort_by(|a, b| a.total_cmp(b)); v[v.len() / 2] }

/// Calcula e desenha o caso padrão de cada módulo `vezes` vezes. Devolve a mediana e o pior total.
pub fn modulos(vezes: usize) -> Result<Vec<Tempo>, String> {
    let vezes = vezes.max(1);
    let mut saida = Vec::new();
    for m in modulos::todos() {
        let form = m.formulario(false);
        let v = Valores::novo(&form, false);
        let (mut c, mut d) = (Vec::new(), Vec::new());
        let mut falta = Vec::new();
        for k in 0..vezes {
            let t = Instant::now();
            let r = crate::modulos::calcular(m.as_ref(), &v);
            c.push(ms(t));
            let t = Instant::now();
            let (svg, _) = doc::montar(&r.blocos, 660.0, false);
            render::svg_para_imagem(&svg, 1.0).map_err(|e| format!("{}: {e}", m.id()))?;
            d.push(ms(t));
            if k == 0 { falta = crate::fontes::sem_desenho(&(svg + &doc::montar(&r.base, 660.0, false).0)); }
        }
        let pior = c.iter().zip(&d).map(|(a, b)| a + b).fold(0.0, f64::max);
        saida.push(Tempo { id: m.id(), titulo: format!("{}: {}", m.grupo(), m.titulo()), calculo: mediana(c), desenho: mediana(d), pior, sem_desenho: falta });
    }
    Ok(saida)
}

/// Memória do processo em MB: (agora, pico). `None` onde o sistema não informa.
#[cfg(windows)]
pub fn memoria() -> Option<(f64, f64)> {
    #[repr(C)]
    struct Contadores { cb: u32, faltas: u32, pico: usize, atual: usize, resto: [usize; 6] }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> isize;
        fn K32GetProcessMemoryInfo(processo: isize, c: *mut Contadores, cb: u32) -> i32;
    }
    let cb = std::mem::size_of::<Contadores>() as u32;
    let mut c = Contadores { cb, faltas: 0, pico: 0, atual: 0, resto: [0; 6] };
    // SAFETY: a estrutura tem o leiaute de PROCESS_MEMORY_COUNTERS e `cb` é o tamanho dela.
    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, cb) };
    (ok != 0).then(|| (c.atual as f64 / 1048576.0, c.pico as f64 / 1048576.0))
}
#[cfg(not(windows))]
pub fn memoria() -> Option<(f64, f64)> {
    let t = std::fs::read_to_string("/proc/self/status").ok()?;
    let kb = |k: &str| t.lines().find(|l| l.starts_with(k))?.split_whitespace().nth(1)?.parse::<f64>().ok();
    Some((kb("VmRSS:")? / 1024.0, kb("VmHWM:")? / 1024.0))
}

/// Memória total do computador em MB.
#[cfg(windows)]
pub fn memoria_total() -> Option<f64> {
    #[repr(C)]
    struct Estado { tam: u32, carga: u32, total: u64, resto: [u64; 6] }
    #[link(name = "kernel32")]
    extern "system" { fn GlobalMemoryStatusEx(e: *mut Estado) -> i32; }
    let mut e = Estado { tam: std::mem::size_of::<Estado>() as u32, carga: 0, total: 0, resto: [0; 6] };
    // SAFETY: a estrutura tem o leiaute de MEMORYSTATUSEX e `tam` é o tamanho dela.
    (unsafe { GlobalMemoryStatusEx(&mut e) } != 0).then(|| e.total as f64 / 1048576.0)
}
#[cfg(not(windows))]
pub fn memoria_total() -> Option<f64> {
    let t = std::fs::read_to_string("/proc/meminfo").ok()?;
    Some(t.lines().find(|l| l.starts_with("MemTotal:"))?.split_whitespace().nth(1)?.parse::<f64>().ok()? / 1024.0)
}

/// Abre a janela ao lado deste programa em modo de medição (`FCE_MEDIR`), que se fecha sozinha, e devolve a linha que ela escreveu.
fn janela() -> Result<String, String> {
    let nome = if cfg!(windows) { "fce.exe" } else { "fce" };
    let exe = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join(nome))).filter(|e| e.exists())
        .ok_or_else(|| format!("{nome} não está na mesma pasta"))?;
    let arq = std::env::temp_dir().join(format!("fce-medir-{}.txt", std::process::id()));
    let t = Instant::now();
    let r = std::process::Command::new(exe).env("FCE_MEDIR", &arq).spawn().and_then(|mut f| {
        // não espera para sempre: num computador sem tela a janela pode não abrir
        loop {
            if let Some(s) = f.try_wait()? { return Ok(s); }
            if t.elapsed().as_secs() >= 60 { f.kill()?; return f.wait(); }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    });
    let total = ms(t);
    let txt = std::fs::read_to_string(&arq);
    let _ = std::fs::remove_file(&arq);
    match (r, txt) {
        (Ok(s), Ok(x)) if s.success() => Ok(format!("{} Do início do programa ao fechamento: {total:.0} ms.", x.trim())),
        (Err(e), _) => Err(e.to_string()),
        _ => Err("a janela não abriu ou fechou antes da hora".into()),
    }
}

/// O texto da medição. O 2º valor é falso quando algum módulo ou a janela falhou.
pub fn relatorio(vezes: usize) -> (String, bool) {
    let mut ok = true;
    let n = |x: f64| crate::unid::fmt_br(x, 1);
    let mut s = format!("FCE {}: medição de desempenho\n", crate::VERSAO);
    s += &format!("Sistema: {} {}; {} núcleo(s) de processador; memória total {}\n\n", std::env::consts::OS, std::env::consts::ARCH,
        std::thread::available_parallelism().map(|x| x.get()).unwrap_or(1), memoria_total().map(|m| format!("{m:.0} MB")).unwrap_or("não informada".into()));
    // a janela vem primeiro: é a abertura mais parecida com a do dia a dia, antes de o sistema guardar os arquivos na memória
    match janela() {
        Ok(l) => s += &format!("Janela: {l}\n\n"),
        Err(e) => { ok = false; s += &format!("Janela: não medida ({e})\n\n"); }
    }
    // a 1ª conta carrega as fontes do sistema: medida à parte, porque só acontece uma vez
    let t = Instant::now();
    crate::fontes::fontes();
    s += &format!("Carregar as fontes: {} ms\n", n(ms(t)));
    match modulos(vezes) {
        Ok(l) => {
            s += &format!("\nMódulo (mediana de {} vezes)              cálculo   desenho   pior total (ms)\n", vezes.max(1));
            for t in &l { s += &format!("{:<40} {:>8} {:>9} {:>10}\n", t.titulo, n(t.calculo), n(t.desenho), n(t.pior)); }
            let mut f: Vec<char> = l.into_iter().flat_map(|t| t.sem_desenho).collect();
            f.sort_unstable(); f.dedup();
            s += &format!("\nSinais sem desenho nas fontes: {}\n", if f.is_empty() { "nenhum".into() } else { f.iter().map(|c| format!("{c} (U+{:04X})", *c as u32)).collect::<Vec<_>>().join(", ") });
            if cfg!(windows) && !f.is_empty() { ok = false; }
        }
        Err(e) => { ok = false; s += &format!("FALHA no desenho: {e}\n"); }
    }
    if let Some((_, pico)) = memoria() { s += &format!("\nMemória da linha de comando (pico): {} MB\n", n(pico)); }
    (s, ok)
}
