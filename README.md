# DTC — TermChat

**Discord Terminal Client for Bot Accounts** é um cliente de terminal orientado a teclado para operar contas de bot do Discord sem depender de uma interface gráfica.

> O projeto está organizado para evoluir por fases: a fundação atual valida a linguagem de comandos e a TUI com dados mockados; a camada Twilight já está isolada e compilável para a integração real.

## Estado atual

A Fase 1 da especificação está implementada: estrutura Rust modular, parser com a regra universal do espaço, sessão mockada, referências hexadecimais temporárias, cabeçalho/área principal/rodapé, histórico de entrada, TAB básico, favoritos persistentes, tópicos, busca local, ações de mensagens e mensagens de erro amigáveis.

A camada de integração real utiliza `twilight-gateway`, `twilight-http` e `twilight-model` e está compilando separadamente. O fluxo da TUI ainda inicia em modo mock para permitir validação sem exigir um token real ou conexão durante testes automatizados. As ações remotas e o consumo de eventos ainda pertencem à próxima fase e não são apresentadas como concluídas.

A auditoria de segurança, arquitetura e qualidade está registrada em [`AUDIT_REPORT.md`](AUDIT_REPORT.md). Entre as correções estão a rejeição de comandos malformados, tratamento de configuração inválida, persistência observável, eliminação de `panic!` operacional, histórico com cursor, IDs locais monotônicos, restauração RAII do terminal e atualização do Ratatui para `0.30.2`.

## Requisitos

É necessário Rust estável recente, com suporte à edição 2021. O projeto usa Tokio, Ratatui, Crossterm, Serde/TOML e Twilight.

## Execução

```bash
cargo run
```

A sessão mockada começa em `RPG > geral`. Digite comandos e pressione Enter. `Ctrl+C` encerra a aplicação e restaura o terminal.

## Linguagem essencial

| Categoria | Exemplos |
| --- | --- |
| Servidor | `<RPG`, `<1`, `!servers` |
| Canal | `>geral`, `>1`, `!channels` |
| Tópico | `^Discussão API`, `^*`, `^1` |
| Histórico | `<<`, `>>` |
| Mensagem | texto normal |
| Escape literal | espaço inicial seguido do texto |
| Consulta | `!users`, `!active`, `!info`, `!perms`, `!id` |
| Favoritos | `!fav`, `!fav +`, `!fav - 1`, `!fav >1` |
| Mensagens | `!edit HEX`, `!delete HEX`, `!reply HEX`, `!react HEX [N]`, `!raw HEX` |
| Utilidades | `!help`, `!att`, `!history`, `!clear`, `!up`, `!down` |
| Pesquisa | `??? texto from:nome in:canal` (os filtros `before`, `after` e `has` ainda informam que não estão implementados no mock) |
| Digitação | `;` |

Linhas iniciadas por um espaço removem exatamente esse primeiro espaço e são enviadas como mensagens literais. Assim, ` >geral` envia `>geral` como texto em vez de navegar.

## Segurança

Tokens não são impressos em logs, não entram no histórico de comandos e, quando persistidos pela configuração, o arquivo é criado no diretório de configuração do usuário com permissões privadas em sistemas Unix. Conteúdo textual externo passa por remoção de sequências de controle do terminal antes da estilização Markdown.

## Verificação

```bash
cargo fmt --all
cargo check
cargo test
cargo clippy --all-targets --all-features -- -D warnings
cargo audit
cargo build --release
```

## Estrutura

A separação de responsabilidades segue a especificação: `parser` transforma texto em ações; `session`, `cache` e `models` representam o estado; `ui` desenha a TUI; `discord` contém os clientes Gateway/REST; `config` cuida da persistência; e `markdown`/`unicode` tratam a apresentação. O núcleo é exportado por `src/lib.rs`, enquanto `src/main.rs` permanece como entrypoint mínimo.
