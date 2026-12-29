# Referências

> Arquivo gerado por `cargo run -p ferramentas -- docs` a partir de `fce-app/dicionario.json` (a mesma lista aparece no programa, em Dicionário › Referências).

"Dados bibliográficos a conferir" quer dizer que a referência foi escrita sem consulta ao original: confira antes de citar.

## Normas

| Referência | Onde aparece | Situação | Nota |
| --- | --- | --- | --- |
| ABNT NBR 6118:2026, 5ª edição, de 11/03/2026. Projeto de estruturas de concreto. | Vigas, flexão composta, pilares, lajes, blocos e sapatas | conferido (texto completo lido) | A situação de cada item usado está na tabela "Base normativa e premissas" do módulo. |
| ABNT NBR 8681:2025. Ações e segurança nas estruturas. Procedimento. | Núcleo comum (coeficientes das ações agrupadas e fatores ψ) e Viga completa | conferido (Tabelas 2, 5 e 6) | Os módulos Viga completa, Lajes, Pilares, Sapatas e Blocos usam as ações agrupadas do núcleo (padrão: NBR 6118, γ = 1,4), e os três primeiros também os fatores ψ; os demais módulos usam γf único. |
| ABNT NBR 6122:2022. Projeto e execução de fundações. | Estacas, sapatas, blocos e viga alavanca | conferido (texto lido por OCR) | Itens usados: 5.6, 5.7, 6.2.1.2.1 e Tabela 2, 6.3.2, 7.6.2, 7.7.1, 8.2.1.2, 8.3, 8.5, 8.6.3 e Tabela 4. |
| ABNT NBR 6484:2020. Solo: sondagem de simples reconhecimento com SPT. Método de ensaio. | Estacas (índice N) | conferido (item 5.2.3) |  |
| ABNT NBR 15200:2024. Projeto de estruturas de concreto em situação de incêndio. | Incêndio em vigas, lajes e pilares | conferido (trechos) | Lidos: 8.1, 8.2 (Tabelas 4 a 13) e 8.3. O programa usa as Tabelas 4 a 7 e 12 e o método analítico do pilar. |
| ABNT NBR 14432. Exigências de resistência ao fogo de elementos construtivos das edificações. | Incêndio (o TRRF é dado de entrada) | a confirmar (texto não lido) |  |
| ABNT NBR 8036:1983. Programação de sondagens de simples reconhecimento dos solos para fundações de edifícios. | Estacas (número mínimo de furos SPT) | conferido (item 4.1.1.2) |  |
| ABNT NBR 11682:2009. Estabilidade de encostas. | Empuxo e muro de arrimo | conferido (7.3.3 e Tabela 4) | Lido em cópia digitalizada: sobrecarga mínima de 20 kPa, terço central e fatores 2,0 (tombamento), 1,5 (deslizamento) e 3,0 (capacidade de carga). |
| ABNT NBR 8953. Concreto para fins estruturais: classificação por grupos de resistência e consistência. | Classes de concreto C20 a C90 | a confirmar (menção pontual) |  |
| ABNT NBR 16258. Estacas pré-moldadas de concreto: requisitos. | Estacas pré-moldadas | a confirmar (menção pontual) |  |

## Autores e métodos

| Referência | Onde aparece | Situação | Nota |
| --- | --- | --- | --- |
| AOKI, N.; VELLOSO, D. A. An approximate method to estimate the bearing capacity of piles. In: Panamerican Conference on Soil Mechanics and Foundation Engineering, 5., 1975, Buenos Aires. Proceedings. v. 1, p. 367-376. | Estacas | conferido (fonte pública) | Tabela clássica de K e α e os fatores F1 e F2 conferidos em Albuquerque et al. (2006). Dados bibliográficos a conferir. |
| DÉCOURT, L.; QUARESMA, A. R. Capacidade de carga de estacas a partir de valores de SPT. In: Congresso Brasileiro de Mecânica dos Solos e Engenharia de Fundações, 6., 1978, Rio de Janeiro. Anais. v. 1, p. 45-53. | Estacas | conferido (fonte pública) | K, α e β conferidos em Albuquerque et al. (2006). Dados bibliográficos a conferir. |
| DÉCOURT, L. (1996). Revisão dos coeficientes α e β do método Décourt-Quaresma. | Estacas | conferido (fonte pública) | Valores conferidos em Albuquerque et al. (2006). Referência completa a localizar. |
| TEIXEIRA, A. H. Projeto e execução de fundações. In: Seminário de Engenharia de Fundações Especiais e Geotecnia, 3., 1996, São Paulo. Anais. v. 1, p. 33-50. | Estacas | conferido (fonte pública secundária) | α e β conferidos em notas de aula públicas de universidades, não no texto original. Classes mistas de solo e as colunas de hélice, Strauss e lama bentonítica são adaptações do programa. Dados bibliográficos a conferir. |
| MONTEIRO, P. F. (1997). Atualização dos coeficientes K e α do método de Aoki-Velloso. | Estacas (opção "Monteiro 1997") | a confirmar (valores não encontrados) | Não encontrei fonte pública com esta tabela; os valores vieram da planilha de origem. Referência completa a localizar. Os fatores F1 e F2 que aparecem em Albuquerque et al. (2006) com asterisco são atribuídos lá a Monteiro (2000). |
| ALBUQUERQUE, P. J. R.; CARVALHO, D.; FERREIRA, C. V.; LOBO, A. S. Comportamento de estacas pré-moldadas e escavadas, instrumentadas, em solo não saturado: a experiência do campo experimental da Unicamp, Campinas. Geotecnia, Lisboa, n. 108, p. 43-66, nov. 2006. | Estacas (fonte de conferência dos coeficientes) | conferido (consultado) | Usado só para conferir coeficientes de Aoki-Velloso e Décourt-Quaresma; não é citado pelo programa nos resultados. |
| BRANSON, D. E. Deformation of concrete structures. New York: McGraw-Hill, 1977. | Flechas (rigidez equivalente) | dados bibliográficos a conferir | A expressão usada é a da NBR 6118:2026, item 17.3.2.1.1. |
| MARCUS, H. Die vereinfachte Berechnung biegsamer Platten. Berlin: Springer. | Lajes (método de Marcus) | dados bibliográficos a conferir | Edição e ano a localizar. O método equivale a uma placa com ν = 0 (ver base normativa de Lajes). |
| CZERNY, F. Tafeln für Rechteckplatten. In: Beton-Kalender 1976. Berlin: Ernst & Sohn, 1976. | Lajes (tabelas de Czerny, ν = 0,2) | dados bibliográficos a conferir | Os coeficientes foram conferidos por diferenças finitas, não com o original. Ver a base normativa de Lajes. |
| SANTOS, P. H. M. dos. Automatização do cálculo de lajes. In: CONTECC, 2019, Palmas. Congresso Técnico Científico da Engenharia e da Agronomia. Palmas: CONFEA, 2019. | Lajes (exemplos de Marcus, de Clímaco, 2013, e de Czerny, de Botelho e Marchetti, 2015) | conferido | Os momentos conferem; as tabelas de Czerny do exemplo são de ν = 0. Ver docs/VALIDACAO.md. |
| BASTOS, P. S. S. Flexão composta e pilares de concreto armado. Notas de aula. Bauru: UNESP, jun. 2024. | Pilares (11 exemplos, item 13) | conferido | Esbeltez e momentos a menos de 0,5 %; armaduras dentro da leitura dos ábacos. Ver docs/VALIDACAO.md. |
| BLÉVOT, J.; FRÉMY, R. Semelles sur pieux. Annales de l'Institut Technique du Bâtiment et des Travaux Publics, Paris, n. 230, 1967. | Blocos sobre estacas e método das bielas da sapata | dados bibliográficos a conferir | A expressão T = Nd·(L − ap)/(8·d) usada na sapata é a clássica do método das bielas. |
| RANKINE, W. J. M. On the stability of loose earth. Philosophical Transactions of the Royal Society of London, v. 147, p. 9-27, 1857. | Empuxo | dados bibliográficos a conferir | Coeficientes conferidos por teste com valores de livro-texto (ver base normativa de Empuxo). |
| COULOMB, C. A. Essai sur une application des règles de maximis et minimis à quelques problèmes de statique, relatifs à l'architecture. Mémoires de Mathématique et de Physique présentés à l'Académie Royale des Sciences, Paris, v. 7, 1776. | Empuxo | dados bibliográficos a conferir |  |
| ASDIP STRUCTURAL SOFTWARE. Cantilever retaining wall: metric. Exemplo de verificação, com o Exemplo 3.16 de um muro em balanço pela BS 8110. Disponível em: https://www.asdipsoft.com. | Muro em L (exemplo publicado) | dados bibliográficos a conferir | Lido só em trechos de busca, não no documento. Empuxo, peso, momentos, fator de deslizamento, tensão máxima e momento do fuste conferem. Ver docs/VALIDACAO.md. |
| JÁKY, J. The coefficient of earth pressure at rest. Journal of the Society of Hungarian Architects and Engineers, Budapest, p. 355-358, 1944. | Empuxo (K0 = 1 − senφ) | dados bibliográficos a conferir |  |
| EN 1992-1-2. Eurocode 2: design of concrete structures. Part 1-2: general rules, structural fire design. | Incêndio em pilares (método analítico) | conferido | A forma do método analítico do pilar, R = 120·(ΣR/120)^1,8, é a da seção 5.3.2 desta norma. A NBR 15200:2024 (8.3.2) adota essa forma com Rμ = 83(1 − μfi), sem a taxa mecânica de armadura ω. |

