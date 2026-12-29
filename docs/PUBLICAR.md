# Publicar uma versão

Publicar é decisão de quem mantém o projeto. A CI só prepara o rascunho.

## Antes

- Nada de texto ou PDF das normas ABNT, planilha, documento ou nome de cliente. O `.gitignore` barra `*.pdf`, `normas/`, `planilhas/` e `clientes/`, mas não lê o conteúdo dos arquivos. O repositório é público, com todo o histórico.
- Os itens "a confirmar" de [CONFERENCIA.md](CONFERENCIA.md) podem ir assim: cada módulo mostra a situação ao usuário.
- Mudança de resultado contra a segurança vai no começo da seção da versão, no `CHANGELOG.md`, em negrito, dizendo quem deve refazer o cálculo.

## Passos

1. Mude a versão em `Cargo.toml`, `Cargo.lock` (com `cargo build`) e `CITATION.cff`, e a data no `CITATION.cff` e no `CHANGELOG.md`. O teste da pasta `ferramentas` confere que são iguais.
2. Mescle no `main` com a CI verde.
3. Crie a etiqueta `vX.Y.Z` no `main`. Pelo site: Releases › Draft a new release › Choose a tag › escreva `vX.Y.Z` › Create new tag, com destino `main`. Pelo terminal: `git tag vX.Y.Z` e `git push origin vX.Y.Z`.
4. A CI repete os testes e cria um **rascunho** com os pacotes de 64 e 32 bits, o manual em PDF, as somas SHA-256 e as mudanças da versão, tiradas do `CHANGELOG.md`.
5. Confira o rascunho e publique.

Se o `main` andou depois da etiqueta e a versão ainda não foi publicada, apague o rascunho e a etiqueta e repita do passo 3. Uma versão publicada não se refaz: a correção sai com número novo.
