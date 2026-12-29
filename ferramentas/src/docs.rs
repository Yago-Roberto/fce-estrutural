//! docs/CONFERENCIA.md e docs/REFERENCIAS.md, a partir de fce-app/textos.json e fce-app/dicionario.json.
use serde_json::Value;

const MODULOS: [(&str, &str); 12] = [
    ("Núcleo comum", "nucleo"), ("Vigas: viga completa", "viga"), ("Vigas: flexão", "flexao"), ("Vigas: cisalhamento e torção", "cisalhamento"),
    ("Pilares", "pilares"), ("Flexão composta", "composta"), ("Lajes", "lajes"), ("Punção", "puncao"), ("Blocos sobre estacas", "blocos"),
    ("Estacas", "estacas"), ("Sapatas", "sapatas"), ("Empuxo e muro de arrimo", "empuxo"),
];

pub fn todos() -> Vec<(&'static str, Vec<u8>)> {
    vec![("docs/CONFERENCIA.md", conferencia(fce_app::modulos::textos()).into_bytes()), ("docs/REFERENCIAS.md", referencias(fce_app::modulos::dicionario::dados()).into_bytes())]
}

fn itens(t: &Value) -> Vec<(&'static str, &Vec<Value>)> {
    let v = |x: &'static str, l: &'_ Value| -> &'static str { assert!(l.is_array(), "textos.json sem a base de {x}"); x };
    MODULOS.iter().map(|(nome, k)| (v(nome, &t["normaBase"][*k]), t["normaBase"][*k].as_array().unwrap()))
        .chain([("Incêndio (NBR 15200)", t["normaBaseInc"].as_array().unwrap())]).collect()
}
fn s<'a>(i: &'a Value, k: &str) -> &'a str { i[k].as_str().unwrap_or("") }
/// 0 conferido, 1 a confirmar, 2 outros.
fn classe(st: &str) -> usize { if st.starts_with("conferido") || st == "recalculado" { 0 } else if st.starts_with("a confirmar") { 1 } else { 2 } }
fn cel(t: &str) -> String { t.replace('|', "\\|").replace('\n', " ") }

fn conferencia(t: &Value) -> String {
    let l = itens(t);
    let mut o = "# Conferência da base normativa\n\n> Arquivo gerado por `cargo run -p ferramentas -- docs` a partir de `fce-app/textos.json`, a mesma lista que a aba Norma mostra. Não edite à mão: mude a origem e gere de novo.\n\nSituação de cada item: **conferido** (lido no texto da norma ou da fonte indicada), **a confirmar** (fonte ainda não conferida) e **outros** (escolha do programa: modelo, premissa, simplificação, escopo, opção do usuário).\n\n## Resumo\n\n| Módulo | Conferido | A confirmar | Outros | Total |\n| --- | ---: | ---: | ---: | ---: |\n".to_string();
    let mut total = [0; 3];
    for (nome, it) in &l {
        let mut c = [0; 3];
        for i in *it { c[classe(s(i, "status"))] += 1; }
        for k in 0..3 { total[k] += c[k]; }
        o += &format!("| {nome} | {} | {} | {} | {} |\n", c[0], c[1], c[2], it.len());
    }
    o += &format!("| **Total** | **{}** | **{}** | **{}** | **{}** |\n\nFlechas e Viga contínua trazem as premissas no próprio módulo (`fce-app/src/modulos/flechas.rs` e `continua.rs`) e não entram na contagem acima.\n\n## Pendências (itens \"a confirmar\")\n\n", total[0], total[1], total[2], total.iter().sum::<i32>());
    for (nome, it) in &l {
        let p: Vec<&Value> = it.iter().filter(|i| classe(s(i, "status")) == 1).collect();
        if p.is_empty() { continue; }
        o += &format!("### {nome}\n\n");
        for i in p { o += &format!("- {} ({}; {})\n", s(i, "par"), s(i, "item"), s(i, "status")); }
        o += "\n";
    }
    o += "## Itens por módulo\n\n";
    for (nome, it) in &l {
        o += &format!("### {nome}\n\n| Parâmetro | Item | Situação |\n| --- | --- | --- |\n");
        for i in *it { o += &format!("| {} | {} | {} |\n", cel(s(i, "par")), cel(s(i, "item")), cel(s(i, "status"))); }
        o += "\n";
    }
    o
}

fn referencias(d: &Value) -> String {
    let mut o = "# Referências\n\n> Arquivo gerado por `cargo run -p ferramentas -- docs` a partir de `fce-app/dicionario.json` (a mesma lista aparece no programa, em Dicionário › Referências).\n\n\"Dados bibliográficos a conferir\" quer dizer que a referência foi escrita sem consulta ao original: confira antes de citar.\n\n".to_string();
    for (nome, tipo) in [("Normas", "norma"), ("Autores e métodos", "autor")] {
        o += &format!("## {nome}\n\n| Referência | Onde aparece | Situação | Nota |\n| --- | --- | --- | --- |\n");
        for r in d["referencias"].as_array().unwrap().iter().filter(|r| r[0] == tipo) {
            o += &format!("| {} |\n", (1..5).map(|k| cel(r[k].as_str().unwrap_or(""))).collect::<Vec<_>>().join(" | "));
        }
        o += "\n";
    }
    o
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Cada linha da base normativa tem parâmetro, item e uma situação do vocabulário, e a norma que ela cita está nas Referências.
    #[test]
    fn base_bem_formada() {
        let refs = referencias(fce_app::modulos::dicionario::dados());
        for (nome, it) in itens(fce_app::modulos::textos()) {
            assert!(it.len() >= 5, "{nome}: base curta");
            for i in it {
                let (par, item, st) = (s(i, "par"), s(i, "item"), s(i, "status"));
                assert!(!par.is_empty() && !item.is_empty(), "{nome}: linha incompleta: {i}");
                let voc = ["conferido", "recalculado", "a confirmar", "modelo do programa", "modelo clássico", "premissa do programa", "simplificação", "escopo", "fora do escopo", "opção do usuário"];
                assert!(voc.iter().any(|v| st.starts_with(v)), "{nome}: situação fora do vocabulário: {st}");
                for (k, _) in format!("{par} {item}").match_indices("NBR ") {
                    let texto = format!("{par} {item}");
                    let num: String = texto[k + 4..].chars().take_while(char::is_ascii_digit).collect();
                    assert!(num.is_empty() || refs.contains(&format!("NBR {num}")), "{nome}: a NBR {num} não está nas Referências");
                }
            }
        }
    }
}
