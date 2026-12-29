# Validação

De onde vem a confiança nos resultados e até onde ela vai. O estado de cada critério de norma está em [CONFERENCIA.md](CONFERENCIA.md).

## Como o cálculo é testado

Os testes rodam a cada mudança do programa, no Linux e no Windows de 64 e 32 bits.

- **Conta refeita por outro caminho** (`fce-core/tests/independente.rs`): cada resultado é obtido de novo, em casos sorteados, por um método diferente do usado no programa. Exemplos: equilíbrio da seção por fibras, placa por diferenças finitas, empuxo pela cunha de Coulomb, torção pela treliça espacial, equilíbrio dos nós do bloco.
- **Casos de referência** (`referencia/`): cerca de 14 mil casos com a entrada e o resultado gravados. Mostram que uma mudança no código não alterou o que não devia. Os motores foram escritos em JavaScript e depois em Rust, com 87.653 casos iguais nos dois. Os que mudaram de propósito foram regravados depois de conferidos.
- **Exemplos do manual** (`fce-app/tests/manual.rs`) e **contas escritas nas memórias** (`fce-app/tests/memoria.rs`), em kN e em kgf.

A verificação em incêndio só foi conferida com as tabelas e o texto da norma, sem outro caminho de cálculo.

## Lajes

| Exemplo | Publicado (kN·m/m) | FCE | Observação |
| --- | --- | --- | --- |
| Marcus, 3,90 × 3,90 m, p = 5 kN/m² (Clímaco, 2013) | M = 2,04; X = 4,75 | 2,05; 4,75 | confere |
| Mesma laje por Czerny (Botelho e Marchetti, 2015) | M = 1,89; X = 5,32 | 2,20; 5,32 | negativo confere; positivo com ν diferente |
| Czerny, 4,15 × 3,15 m, tipo 2A, q = 5,60 (Nelso Schneider) | Mx = 2,56; My = 1,87; Xy = 5,79 | 2,92; 2,34; 5,79 | idem |

As tabelas dos dois exemplos de Czerny são de ν = 0; as do programa, de ν = 0,2, como pede a NBR 6118:2026 (14.7.3). Os negativos não mudam. Os positivos convertidos por Mx + ν·My ficam a até 3 % do programa.

Placa em elementos finitos, usada no método MEF e nas cargas localizadas:

| Caso | Referência | Diferença |
| --- | --- | --- |
| Três bordas apoiadas e uma livre, b/a de 0,5, 1 e 2, ν = 0,3 | Timoshenko e Woinowsky-Krieger | flecha até 2 %, momento na borda livre até 3 % |
| Duas opostas apoiadas, uma engastada e uma livre, b/a = 1 | a mesma | flecha até 2 %, momento na borda livre até 3 % |
| Carga parcial | série de Navier | de 0 a 5 % acima |
| Balanço de 1,50 m, h = 12 cm | M = p·l²/2 | momento 2 % acima |
| Quatro bordas com apoio, casos 1, 3, 4 e 6 | Czerny, no próprio programa | negativos até 3 %, flecha até 6 % |

Aberturas: em 12 lajes de 4×4 a 4×8 m com aberturas de 0,40 a 1,00 m, o momento médio da faixa ao lado, por elementos finitos, ficou entre 27 % e 80 % do que o programa usa. O pico encostado na abertura chegou a 1,4 vez; é onde fica o reforço.

Punção: contornos e módulos plásticos batem com as fórmulas fechadas da norma a menos de 0,001 %. Não houve comparação com exemplo publicado.

## Pilares

Os 11 exemplos do item 13 da apostila de pilares do Prof. P. S. S. Bastos (UNESP, jun. 2024):

| Grandeza | Diferença para o publicado |
| --- | --- |
| λ, λ1, M1d,mín e Md pela curvatura | até 0,4 % |
| Md pela rigidez κ | até 0,4 %, menos no exemplo 13.3.1 |
| As (a publicação lê ábacos) | até cerca de 2 cm², dentro da leitura de ω |

No 13.3.1, a publicação não aplica o momento mínimo pelo método da rigidez. O programa aplica e dá cerca de 55 % a mais, a favor da segurança.

A flexão oblíqua foi conferida com uma grade fina de fibras, com menos de 2 % de diferença.

## Blocos

Fórmulas de Blévot: iguais para 2 e 4 estacas e a menos de 2 % para 3.

## Muro de arrimo

Muro em balanço publicado (Exemplo 3.16, BS 8110, divulgado pela ASDIP), com fuste de 0,40 × 5,00 m, base de 4,00 × 0,40 m e ponta de 0,70 m. O exemplo foi lido em trechos de busca, não no documento original.

| Grandeza | Publicado | FCE |
| --- | ---: | ---: |
| Empuxo horizontal (kN/m) | 92,3 | 92,3 |
| Peso (kN/m) | 361,9 | 361,9 |
| Momento estabilizante (kN·m/m) | 822,5 | 822,5 |
| Momento de tombamento (kN·m/m) | 166,2 | 166,2 |
| FS de deslizamento | 1,56 | 1,57 |
| Tensão máxima (kPa) | 116 | 116 |
| Momento de cálculo do fuste (kN·m/m) | 184,7 | 184,7 |

## O que falta

Casos reais de lajes, blocos, estacas e sapata rígida, e de viga e pilar pela NBR 6118:2026. Se você tiver um exemplo publicado ou um caso que possa compartilhar sem dados do cliente, abra uma [issue](https://github.com/yago-roberto/fce-estrutural/issues).
