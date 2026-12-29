# Como criar um módulo novo

Um módulo tem o **motor** (cálculo, em `fce-core`), a **tela** (em `fce-app/src/modulos/`), os **textos** (base normativa, fórmulas, verbetes) e os **testes**. O módulo de punção é um bom modelo: `fce-core/src/pun.rs` e `fce-app/src/modulos/pun.rs`.

## Motor

1. Crie `fce-core/src/<modulo>.rs` e declare em `lib.rs`. Diga no cabeçalho as unidades, a convenção de sinais e os itens da norma. Trabalhe em kN, kPa e MPa.
2. Materiais, ancoragem, taxa mínima, cortante de laje, cobrimento, fissura, combinações, verificação e quantitativo estão em `nucleo.rs`. Use de lá em vez de repetir a conta.
3. Campo numérico ausente vale NaN e a validação recusa, com a lista de erros. Nunca pânico por causa de dado.
4. Registre a função em `api.rs` (`APIS` e `despachar`) e, se ela for de uso direto, um caso em `fce-app/exemplos.json`.

## Tela

1. Crie `fce-app/src/modulos/<id>.rs`, que implementa `Modulo`, e registre em `modulos/mod.rs` (a ordem da lista é a das abas).
2. O formulário usa as peças de `formulario.rs`: `num`, `num_opc` (pode ficar em branco), `lista`, `alterna`, `marca` e `grade` (tabela). Seções recolhíveis levam um resumo (`com_resumo`); campos condicionais, `.se(id, valor)`.
3. Dê a unidade interna do campo (`Some("kN")`): a troca para kgf é automática. `v.num(id)` já devolve em unidade interna.
4. O resultado é uma lista de blocos (`doc.rs`): situação, números, verificações, tabela, figura, nota. Escreva os textos em kN, com a unidade em **cada** número: "Nk = 450,0 kN + 200,0 kN". O que não tem unidade não é convertido. O teste `fce-app/tests/memoria.rs` refaz as contas escritas em kN e em kgf.
5. Etiqueta colorida é para a exceção. O que atende fica em texto discreto, cada número aparece uma vez e a conta vai na memória.
6. Veja o resultado sem abrir a janela: `fce-cli desenhar <id> saida.png [campo=valor ...] [--kgf]`.

## Textos

1. **Base normativa**, em `fce-app/textos.json`, uma linha por critério: `par` (o que o programa faz, com a fórmula), `item` (norma e item) e `status`:
   - `conferido`: você leu o critério no texto da norma indicada. Pode levar complemento: `conferido (fonte pública)`.
   - `a confirmar`: a fonte ainda não foi conferida. Vira pendência em [CONFERENCIA.md](CONFERENCIA.md).
   - `modelo do programa`, `premissa do programa`, `simplificação`, `recalculado`, `escopo (não verificado)`, `opção do usuário`: escolhas do programa, que a norma não exige. Diga na própria frase o que a norma pede e o que o programa faz de diferente.

   Não marque "conferido" sem ter lido o texto. Uma linha do núcleo comum aparece também no módulo com `"tambem": "<chave>"`.
2. **Fórmulas** da memória, no mesmo arquivo.
3. **Referências e verbetes**, em `fce-app/dicionario.json`. O teste reprova norma citada na base e ausente das Referências.
4. Rode `cargo run -p ferramentas -- docs`.

## Testes

1. Valores de referência calculados à mão ou por outro programa, com a fonte no comentário. Não copie a saída do próprio motor.
2. Vetores em `referencia/<Modulo>.<funcao>.json.gz`: uma lista de `{ "args": [...], "out": {...} }` que passe por todas as recusas, avisos e opções. Com `out` nulo, `FCE_REGRAVAR=1 cargo test -p fce-core --test golden` preenche a primeira vez. Confira as saídas antes de guardar. Acrescente a linha em `paridade!`, em `fce-core/tests/golden.rs`.
3. Todo número novo da tela em kN e em kgf: o autoteste percorre os dois.

## Antes de entregar

- `cargo test --release` e o autoteste da janela, sem falha.
- `CHANGELOG.md`, `docs/MANUAL.md` e a lista de pendências em `docs/CONFERENCIA.md` em dia.
- Nada de texto de norma da ABNT nem de documento de cliente no repositório. O `.gitignore` já barra `*.pdf`, `normas/`, `planilhas/` e `clientes/`.
