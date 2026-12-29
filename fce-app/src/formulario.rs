//! Descrição dos formulários (campos, listas, seções) e valores digitados. A janela monta os controles a partir disto;
//! os módulos só dizem o que existe e leem os valores já convertidos para kN, kPa e MPa.
use crate::unid;
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub struct Opcao { pub valor: String, pub rotulo: String }

pub fn op(valor: &str, rotulo: &str) -> Opcao { Opcao { valor: valor.into(), rotulo: rotulo.into() } }

#[derive(Clone, Debug)]
pub enum Tipo {
    /// Número; `unid` em kN/kPa/MPa/m/cm... (só as de `unid::fat` convertem no modo kgf).
    Num { unid: Option<String>, dica: String },
    /// Lista suspensa.
    Lista(Vec<Opcao>),
    /// Escolha entre poucas opções, em botões lado a lado.
    Alterna(Vec<Opcao>),
    /// Caixa de marcar ("1" / "0").
    Marca,
    /// Tabela de entrada com número variável de linhas (vãos, camadas de solo, cargas pontuais...).
    Grade(Grade),
    /// Escolha entre várias opções, todas à mostra, uma embaixo da outra.
    Escolha(Vec<Opcao>),
    /// Texto corrido, sem valor.
    Nota(String),
    /// Botões lado a lado, sem valor.
    Acoes(Vec<Acao>),
}

/// Botão no meio do formulário. A janela sabe o que fazer com o `nome`.
#[derive(Clone, Debug)]
pub struct Acao { pub nome: &'static str, pub rotulo: String, pub principal: bool }

#[derive(Clone, Debug)]
pub struct Coluna {
    pub id: String,
    pub rotulo: String,
    /// Unidade interna (kN, kPa, MPa, m, cm...): converte no modo kgf quando `unid::fat` conhece.
    pub unid: Option<String>,
    /// Se houver, a célula é uma lista suspensa.
    pub lista: Option<Vec<Opcao>>,
    /// Fica fora da tabela na janela: aparece embaixo, com este nome, só para a linha escolhida.
    pub detalhe: Option<String>,
    /// Não vale (e não aparece embaixo) quando a coluna dada tem este valor.
    pub nao_se: Option<(usize, String)>,
}

impl Coluna {
    pub fn detalhe(mut self, nome: &str) -> Self { self.detalhe = Some(nome.into()); self }
    pub fn nao_se(mut self, coluna: usize, valor: &str) -> Self { self.nao_se = Some((coluna, valor.into())); self }
}

pub fn coluna(id: &str, rotulo: &str, unid: Option<&str>) -> Coluna { Coluna { id: id.into(), rotulo: rotulo.into(), unid: unid.map(str::to_string), lista: None, detalhe: None, nao_se: None } }
pub fn coluna_lista(id: &str, rotulo: &str, opcoes: Vec<Opcao>) -> Coluna { Coluna { id: id.into(), rotulo: rotulo.into(), unid: None, lista: Some(opcoes), detalhe: None, nao_se: None } }

#[derive(Clone, Debug)]
pub struct Grade {
    pub colunas: Vec<Coluna>,
    /// Linhas iniciais (texto de cada célula, nas unidades internas).
    pub ini: Vec<Vec<String>>,
    pub min: usize,
    pub max: usize,
    /// "+ linha" acrescenta uma linha em branco (cargas); sem isto copia a última (vãos, camadas).
    pub nova_vazia: bool,
    /// O que é cada linha ("Vão", "Camada"): nomeia a linha escolhida e os botões. Vazio: "Linha".
    pub linha: String,
    /// O número de linhas acompanha outra tabela: a janela não oferece acrescentar nem tirar.
    pub presa: bool,
}

/// Condição de visibilidade de um campo.
#[derive(Clone, Debug)]
pub enum Cond {
    Igual(String, String),
    Diferente(String, String),
    /// Alguma destas tabelas tem linhas.
    Linhas(Vec<String>),
}

#[derive(Clone, Debug)]
pub struct Campo {
    pub id: String,
    pub rotulo: String,
    pub tipo: Tipo,
    pub padrao: String,
    /// Só aparece quando todas as condições valem.
    pub visivel: Vec<Cond>,
}

pub fn num(id: &str, rotulo: &str, unid: Option<&str>, padrao: &str) -> Campo {
    Campo { id: id.into(), rotulo: rotulo.into(), tipo: Tipo::Num { unid: unid.map(str::to_string), dica: String::new() }, padrao: padrao.into(), visivel: Vec::new() }
}
pub fn num_opc(id: &str, rotulo: &str, unid: Option<&str>, dica: &str) -> Campo {
    Campo { id: id.into(), rotulo: rotulo.into(), tipo: Tipo::Num { unid: unid.map(str::to_string), dica: dica.into() }, padrao: String::new(), visivel: Vec::new() }
}
pub fn lista(id: &str, rotulo: &str, opcoes: Vec<Opcao>, padrao: &str) -> Campo {
    Campo { id: id.into(), rotulo: rotulo.into(), tipo: Tipo::Lista(opcoes), padrao: padrao.into(), visivel: Vec::new() }
}
pub fn alterna(id: &str, opcoes: Vec<Opcao>, padrao: &str) -> Campo {
    Campo { id: id.into(), rotulo: String::new(), tipo: Tipo::Alterna(opcoes), padrao: padrao.into(), visivel: Vec::new() }
}
pub fn marca(id: &str, rotulo: &str, padrao: bool) -> Campo {
    Campo { id: id.into(), rotulo: rotulo.into(), tipo: Tipo::Marca, padrao: if padrao { "1" } else { "0" }.into(), visivel: Vec::new() }
}
pub fn escolha(id: &str, opcoes: Vec<Opcao>, padrao: &str) -> Campo {
    Campo { id: id.into(), rotulo: String::new(), tipo: Tipo::Escolha(opcoes), padrao: padrao.into(), visivel: Vec::new() }
}
pub fn nota(texto: &str) -> Campo { Campo { id: String::new(), rotulo: String::new(), tipo: Tipo::Nota(texto.into()), padrao: String::new(), visivel: Vec::new() } }
pub fn acoes(l: &[(&'static str, &str)]) -> Campo {
    let l = l.iter().map(|(n, r)| Acao { nome: n, rotulo: r.to_string(), principal: false }).collect();
    Campo { id: String::new(), rotulo: String::new(), tipo: Tipo::Acoes(l), padrao: String::new(), visivel: Vec::new() }
}
/// Tabela de entrada: `ini` = linhas iniciais; `min`/`max` = limites de linhas.
pub fn grade(id: &str, rotulo: &str, colunas: Vec<Coluna>, ini: Vec<Vec<&str>>, min: usize, max: usize) -> Campo {
    let ini = ini.into_iter().map(|l| l.into_iter().map(str::to_string).collect()).collect();
    Campo { id: id.into(), rotulo: rotulo.into(), tipo: Tipo::Grade(Grade { colunas, ini, min, max, nova_vazia: false, linha: String::new(), presa: false }), padrao: String::new(), visivel: Vec::new() }
}
impl Campo {
    /// A ação mais usada da seção, na cor de destaque.
    pub fn principal(mut self) -> Self { if let Tipo::Acoes(l) = &mut self.tipo { for a in l { a.principal = true; } } self }
    /// Tabela de entrada em que "+ linha" acrescenta uma linha em branco (em vez de copiar a última).
    pub fn linha_nova_vazia(mut self) -> Self { if let Tipo::Grade(g) = &mut self.tipo { g.nova_vazia = true; } self }
    /// Nome de cada linha da tabela.
    pub fn linha(mut self, nome: &str) -> Self { if let Tipo::Grade(g) = &mut self.tipo { g.linha = nome.into(); } self }
    /// Tabela cujas linhas acompanham as de outra.
    pub fn presa(mut self) -> Self { if let Tipo::Grade(g) = &mut self.tipo { g.presa = true; } self }
    /// Só aparece quando o campo `id` tem o valor `valor`.
    pub fn se(mut self, id: &str, valor: &str) -> Self { self.visivel.push(Cond::Igual(id.into(), valor.into())); self }
    /// Só aparece quando o campo `id` NÃO tem o valor `valor`.
    pub fn se_nao(mut self, id: &str, valor: &str) -> Self { self.visivel.push(Cond::Diferente(id.into(), valor.into())); self }
}

#[derive(Clone, Debug, Default)]
pub struct Secao {
    pub titulo: String,
    pub campos: Vec<Campo>,
    /// Texto de ajuda abaixo dos campos.
    pub dica: String,
    /// Seção que começa fechada (como "Coeficientes de ponderação").
    pub recolhivel: bool,
    /// A seção inteira só aparece quando todas as condições valem.
    pub visivel: Vec<Cond>,
    /// O que a linha da seção fechada diz do que tem dentro. Sem isto, vale a contagem das tabelas.
    pub resumo: Option<fn(&Valores) -> String>,
}

pub fn secao(titulo: &str, campos: Vec<Campo>, dica: &str) -> Secao { Secao { titulo: titulo.into(), campos, dica: dica.into(), recolhivel: false, visivel: Vec::new(), resumo: None } }
pub fn secao_fechada(titulo: &str, campos: Vec<Campo>, dica: &str) -> Secao { Secao { titulo: titulo.into(), campos, dica: dica.into(), recolhivel: true, visivel: Vec::new(), resumo: None } }
impl Secao {
    pub fn com_resumo(mut self, f: fn(&Valores) -> String) -> Self { self.resumo = Some(f); self }
    /// O que mostrar ao lado do título com a seção fechada.
    pub fn resumido(&self, v: &Valores) -> String {
        if let Some(f) = self.resumo { return f(v); }
        let mut g = self.campos.iter().filter(|c| matches!(c.tipo, Tipo::Grade(_))).peekable();
        if g.peek().is_none() { return String::new(); }
        let linha = match &g.peek().unwrap().tipo { Tipo::Grade(g) => g.linha.to_lowercase(), _ => String::new() };
        match g.map(|c| v.linhas(&c.id)).sum::<usize>() { 0 => "não há".into(), n if linha.is_empty() => n.to_string(), 1 => format!("1 {linha}"), n => format!("{n} {linha}s") }
    }
    /// A seção só aparece quando alguma destas tabelas tem linhas.
    pub fn com_linhas(mut self, ids: &[&str]) -> Self { self.visivel.push(Cond::Linhas(ids.iter().map(|i| i.to_string()).collect())); self }
    /// A seção só aparece quando o campo `id` tem o valor `valor`.
    pub fn se(mut self, id: &str, valor: &str) -> Self { self.visivel.push(Cond::Igual(id.into(), valor.into())); self }
    /// A seção só aparece quando o campo `id` NÃO tem o valor `valor`.
    pub fn se_nao(mut self, id: &str, valor: &str) -> Self { self.visivel.push(Cond::Diferente(id.into(), valor.into())); self }
}

#[derive(Clone, Debug, Default)]
pub struct Formulario { pub secoes: Vec<Secao> }

impl Formulario {
    pub fn campos(&self) -> impl Iterator<Item = &Campo> { self.secoes.iter().flat_map(|s| s.campos.iter()) }
}

/// Valores como digitados (no modo atual de unidade) + a unidade de cada campo, para devolver tudo em kN.
#[derive(Clone, Debug, Default)]
pub struct Valores {
    txt: BTreeMap<String, String>,
    unid: BTreeMap<String, String>,
    grades: BTreeMap<String, Vec<Vec<String>>>,
    defs: BTreeMap<String, Grade>,
    pub kgf: bool,
}

impl Valores {
    /// Valores iniciais do formulário (os padrões dos campos, já no modo de unidade pedido).
    pub fn novo(f: &Formulario, kgf: bool) -> Self {
        let mut v = Valores { kgf, ..Default::default() };
        for c in f.campos() {
            if matches!(c.tipo, Tipo::Nota(_) | Tipo::Acoes(_)) { continue; }
            if let Tipo::Grade(g) = &c.tipo {
                let linhas = g.ini.iter().map(|l| g.colunas.iter().enumerate().map(|(i, co)| {
                    let t = l.get(i).cloned().unwrap_or_default();
                    match &co.unid { Some(u) => unid::int_para_texto(&t, u, kgf), None => t }
                }).collect()).collect();
                v.grades.insert(c.id.clone(), linhas);
                v.defs.insert(c.id.clone(), g.clone());
                continue;
            }
            let u = match &c.tipo { Tipo::Num { unid: Some(u), .. } => Some(u.clone()), _ => None };
            let t = match &u { Some(u) => unid::int_para_texto(&c.padrao, u, kgf), None => c.padrao.clone() };
            if let Some(u) = u { v.unid.insert(c.id.clone(), u); }
            v.txt.insert(c.id.clone(), t);
        }
        v
    }

    pub fn definir(&mut self, id: &str, valor: &str) { self.txt.insert(id.to_string(), valor.to_string()); }

    /// Grava um texto dado na unidade interna (kN, kPa, MPa), convertido para o modo atual. Campo desconhecido é ignorado.
    pub fn definir_int(&mut self, id: &str, interno: &str) {
        if !self.txt.contains_key(id) { return; }
        let t = match self.unid.get(id) { Some(u) => unid::int_para_texto(interno, u, self.kgf), None => interno.to_string() };
        self.txt.insert(id.to_string(), t);
    }

    /// Texto digitado.
    pub fn txt(&self, id: &str) -> &str { self.txt.get(id).map(|s| s.as_str()).unwrap_or("") }

    /// Número em kN/kPa/MPa (convertido de kgf se for o caso). NaN se vazio ou ilegível.
    pub fn num(&self, id: &str) -> f64 {
        let t = self.txt(id);
        let t = match self.unid.get(id) { Some(u) => unid::texto_para_int(t, u, self.kgf), None => t.to_string() };
        unid::parse_br(&t)
    }

    pub fn marcado(&self, id: &str) -> bool { self.txt(id) == "1" }

    // ----- tabelas de entrada -----

    /// Número de linhas da tabela `id`.
    pub fn linhas(&self, id: &str) -> usize { self.grades.get(id).map(|g| g.len()).unwrap_or(0) }

    fn coluna_de(&self, id: &str, c: usize) -> Option<&Coluna> { self.defs.get(id).and_then(|g| g.colunas.get(c)) }

    /// Texto da célula (linha `r`, coluna `c`) como digitado.
    pub fn cel(&self, id: &str, r: usize, c: usize) -> &str {
        self.grades.get(id).and_then(|g| g.get(r)).and_then(|l| l.get(c)).map(|s| s.as_str()).unwrap_or("")
    }

    /// Número da célula, em unidades internas. NaN se vazia ou ilegível.
    pub fn cel_num(&self, id: &str, r: usize, c: usize) -> f64 {
        let t = self.cel(id, r, c);
        let t = match self.coluna_de(id, c).and_then(|co| co.unid.as_deref()) { Some(u) => unid::texto_para_int(t, u, self.kgf), None => t.to_string() };
        unid::parse_br(&t)
    }

    /// Uma cópia das linhas da tabela, com todas as colunas.
    pub fn grade(&self, id: &str) -> Vec<Vec<String>> { self.grades.get(id).cloned().unwrap_or_default() }

    /// Substitui todas as linhas de uma tabela de entrada.
    pub fn def_grade(&mut self, id: &str, linhas: Vec<Vec<String>>) {
        if self.defs.contains_key(id) { self.grades.insert(id.to_string(), linhas); }
    }

    pub fn def_cel(&mut self, id: &str, r: usize, c: usize, valor: &str) {
        if let Some(l) = self.grades.get_mut(id).and_then(|g| g.get_mut(r)) { if let Some(x) = l.get_mut(c) { *x = valor.to_string(); } }
    }

    /// Acrescenta uma linha (cópia da última, ou em branco) se couber no limite.
    pub fn add_linha(&mut self, id: &str) {
        let (max, nc, vazia) = self.defs.get(id).map(|g| (g.max, g.colunas.len(), g.nova_vazia)).unwrap_or((0, 0, false));
        if let Some(g) = self.grades.get_mut(id) {
            if g.len() < max {
                let nova = if vazia { vec![String::new(); nc] } else { g.last().cloned().unwrap_or_else(|| vec![String::new(); nc]) };
                g.push(nova);
            }
        }
    }

    /// Acrescenta uma linha logo depois da linha `r`, cópia dela (ou em branco). Devolve o lugar da nova.
    pub fn inserir_linha(&mut self, id: &str, r: usize) -> Option<usize> {
        let (max, nc, vazia) = self.defs.get(id).map(|g| (g.max, g.colunas.len(), g.nova_vazia))?;
        let g = self.grades.get_mut(id)?;
        if g.len() >= max { return None; }
        let nova = if vazia { None } else { g.get(r).cloned() }.unwrap_or_else(|| vec![String::new(); nc]);
        let onde = (r + 1).min(g.len());
        g.insert(onde, nova);
        Some(onde)
    }

    /// Tira a linha `r` se sobrar o mínimo.
    pub fn tirar_linha(&mut self, id: &str, r: usize) -> bool {
        let min = self.defs.get(id).map_or(0, |g| g.min);
        match self.grades.get_mut(id) { Some(g) if g.len() > min && r < g.len() => { g.remove(r); true } _ => false }
    }

    /// Passa os textos digitados para outro modo de unidade (kN ⇄ kgf), sem mudar o valor físico.
    pub fn mudar_modo(&mut self, kgf: bool) {
        if kgf == self.kgf { return; }
        let ids: Vec<String> = self.unid.keys().cloned().collect();
        for id in ids {
            let u = self.unid[&id].clone();
            let t = self.txt(&id).to_string();
            let interno = unid::texto_para_int(&t, &u, self.kgf);
            self.txt.insert(id, unid::int_para_texto(&interno, &u, kgf));
        }
        let atual = self.kgf;
        let defs = self.defs.clone();
        for (id, linhas) in self.grades.iter_mut() {
            let Some(d) = defs.get(id) else { continue };
            for l in linhas.iter_mut() {
                for (ci, cel) in l.iter_mut().enumerate() {
                    if let Some(u) = d.colunas.get(ci).and_then(|c| c.unid.as_deref()) {
                        let interno = unid::texto_para_int(cel, u, atual);
                        *cel = unid::int_para_texto(&interno, u, kgf);
                    }
                }
            }
        }
        self.kgf = kgf;
    }

    /// Valores em unidades internas (kN, kPa, MPa), independentes do modo atual; para salvar o caso.
    pub fn exportar(&self) -> serde_json::Value {
        let mut m = serde_json::Map::new();
        for (id, t) in &self.txt {
            let t = match self.unid.get(id) { Some(u) => unid::texto_para_int(t, u, self.kgf), None => t.clone() };
            m.insert(id.clone(), serde_json::Value::String(t));
        }
        let mut gs = serde_json::Map::new();
        for (id, linhas) in &self.grades {
            let ls: Vec<serde_json::Value> = linhas.iter().map(|l| serde_json::Value::Array(l.iter().enumerate().map(|(ci, t)| {
                let t = match self.coluna_de(id, ci).and_then(|c| c.unid.as_deref()) { Some(u) => unid::texto_para_int(t, u, self.kgf), None => t.clone() };
                serde_json::Value::String(t)
            }).collect())).collect();
            gs.insert(id.clone(), serde_json::Value::Array(ls));
        }
        if !gs.is_empty() { m.insert("#grades".into(), serde_json::Value::Object(gs)); }
        serde_json::Value::Object(m)
    }

    /// Lê valores salvos por `exportar` (campos que o formulário não tem são ignorados).
    pub fn importar(&mut self, v: &serde_json::Value) {
        let Some(o) = v.as_object() else { return };
        let ids: Vec<String> = self.txt.keys().cloned().collect();
        for id in ids {
            let Some(t) = o.get(&id).and_then(|x| x.as_str()) else { continue };
            let t = match self.unid.get(&id) { Some(u) => unid::int_para_texto(t, u, self.kgf), None => t.to_string() };
            self.txt.insert(id, t);
        }
        if let Some(gs) = o.get("#grades").and_then(|x| x.as_object()) {
            let defs = self.defs.clone();
            for (id, linhas) in gs {
                let (Some(d), Some(ls)) = (defs.get(id), linhas.as_array()) else { continue };
                let novas: Vec<Vec<String>> = ls.iter().take(d.max).map(|l| d.colunas.iter().enumerate().map(|(ci, co)| {
                    let t = l.get(ci).and_then(|x| x.as_str()).unwrap_or("").to_string();
                    match &co.unid { Some(u) => unid::int_para_texto(&t, u, self.kgf), None => t }
                }).collect()).collect();
                if novas.len() >= d.min { self.grades.insert(id.clone(), novas); }
            }
        }
    }

    fn cond_ok(&self, conds: &[Cond]) -> bool {
        conds.iter().all(|k| match k {
            Cond::Igual(id, v) => self.txt(id) == v,
            Cond::Diferente(id, v) => self.txt(id) != v,
            Cond::Linhas(ids) => ids.iter().any(|i| self.linhas(i) > 0),
        })
    }

    /// O campo está visível com os valores atuais?
    pub fn visivel(&self, c: &Campo) -> bool { self.cond_ok(&c.visivel) }

    /// A seção está visível com os valores atuais?
    pub fn secao_visivel(&self, s: &Secao) -> bool { self.cond_ok(&s.visivel) }
}
