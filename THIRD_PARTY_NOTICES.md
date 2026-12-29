# Avisos de terceiros

Os programas `fce-cli` e `fce` levam bibliotecas em Rust sob licenças permissivas (MIT, Apache-2.0, BSD, Zlib, Unicode-3.0 e semelhantes) e a janela leva o [FLTK](https://www.fltk.org) (pelo fltk-rs 1.5.24), sob LGPL 2 com exceção para ligação estática. Essa exceção pede que o programa diga que usa o FLTK:

> O `fce` se baseia em parte no trabalho do projeto FLTK (https://www.fltk.org).  
> *fce is based in part on the work of the FLTK project (https://www.fltk.org).*

`cargo run -p ferramentas -- licencas saida.txt` junta a lista e os textos; no pacote do Windows eles estão em `licencas/executaveis.txt`.

Ícones de comando da janela (arquivo, exportar, ajustes, apagar, colar e semelhantes, em `fce-app/icones/`): [Fluent UI System Icons](https://github.com/microsoft/fluentui-system-icons) 1.1.348, © Microsoft Corporation, licença MIT, com o texto em `fce-app/icones/LICENCA.txt`. O logo e os ícones coloridos das abas são do FCE.

As normas da ABNT citadas pelo programa não fazem parte deste repositório e têm direito autoral próprio.
