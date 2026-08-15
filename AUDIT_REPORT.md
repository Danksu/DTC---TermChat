# Relatório de Auditoria, Refatoração e Validação — DTC TermChat

**Data da auditoria:** 14/08/2026
**Escopo:** repositório completo disponível em `Danksu/DTC---TermChat`, com foco na CLI/TUI Rust, parser, sessão, persistência, integração Twilight, dependências, ciclo de vida do terminal, testes e documentação.

## Resumo executivo

O estado inicial era uma fundação compilável da Fase 1, deliberadamente iniciada em modo mock, com a camada Twilight ainda isolada e não conectada ao fluxo da TUI. A linha de base compilava e possuía três testes de parser, mas apresentava warnings, tratamento silencioso de falhas de configuração e persistência, um `panic!` em estado inválido, validação permissiva de comandos, navegação de histórico incompleta, risco de colisão de IDs locais após exclusões e múltiplos arquivos vazios que simulavam módulos não utilizados.

As correções foram incrementais. O parser agora rejeita argumentos ausentes, inválidos e subcomandos malformados; a configuração inválida não é mais convertida silenciosamente em defaults; falhas de persistência são exibidas; a sessão não entra em panic quando falta contexto; alvos de resposta não são consumidos quando uma operação falha por permissão; IDs locais não são reutilizados; o histórico possui cursor real; a restauração do terminal usa RAII; o núcleo foi separado em biblioteca e binário; os arquivos-placeholder vazios foram removidos; a saída externa recebe sanitização de controles de terminal; e o Ratatui foi atualizado para `0.30.2`, eliminando as advisories transitivas encontradas no lockfile anterior.

> **Conclusão:** a fundação ficou mais segura, testável e previsível. A integração real com Discord continua explicitamente não concluída: a aplicação ainda inicia em modo mock e as operações `!edit`, `!delete`, `!reply`, `!react` e `!conv` não estão ligadas ao REST na TUI. Essa limitação já existia e permanece registrada para a próxima fase, em vez de ser apresentada como funcionalidade pronta.

## Classificação de evidências

| Classificação | Significado aplicado neste relatório |
| --- | --- |
| **CONFIRMADO** | Observado no código ou reproduzido por comando/teste executado. |
| **PROVÁVEL** | Inferido tecnicamente a partir do código, mas sem teste de ambiente externo ou benchmark específico. |
| **INCERTO** | Requer token real, terminal interativo específico, sistema operacional adicional, carga representativa ou serviço externo. |

## Problemas confirmados e correções

| Severidade | Problema e local | Causa | Correção | Validação |
| --- | --- | --- | --- | --- |
| P1 | `Session::visible_messages_mut` podia executar `panic!` sem contexto. | O método assumia que guild/canal/tópico sempre existiam. | A API passou a retornar `Option<&mut Vec<Message>>`; chamadores tratam ausência com mensagem de erro ou retorno seguro. | Teste `missing_message_context_is_safe`; `cargo test` passou. |
| P1 | `App::new` usava `Config::load().unwrap_or_default()`. | Falhas de leitura e TOML inválido eram mascaradas. | A inicialização agora propaga erro contextualizado até `main`. | `cargo check` e teste completo passaram; não foi usado arquivo de configuração inválido durante a execução interativa. |
| P1 | Erros de `Config::save` eram ignorados em histórico e favoritos. | Chamadas `let _ = ...` descartavam falhas de disco/permissão. | Persistência foi centralizada em `persist_config`; a UI diferencia sucesso de falha. O histórico também preserva o erro após a execução do comando. | Compilação, Clippy e testes passaram; falha real de filesystem não foi simulada. |
| P2 | `!edit`, `!delete`, `!reply` e `!react` mostravam sucesso como se fossem remotos no mock. | A implementação operava apenas em memória, mas usava mensagens ambíguas. | O feedback agora declara “modo mock” ou “localmente”. | Revisão estática do fluxo e testes de regressão da sessão. |
| P2 | Argumentos ausentes ou inválidos eram convertidos em strings vazias; `!fav` malformado podia cair em listagem. | Parser permissivo sem tipo de erro estruturado. | Adicionado `Command::Invalid`, validação de HEX, aridade, escolhas de reação e filtros conhecidos. | Quatro testes de parser, incluindo casos malformados, passaram. |
| P2 | `!reply` consumia o alvo antes da validação de permissão. | `reply_target.take()` ocorria antes de confirmar envio. | A permissão é verificada primeiro; o alvo só é consumido após a validação. | Teste `reply_target_survives_permission_failure` passou. |
| P2 | IDs locais eram derivados de `messages.len() + 1`. | Excluir a última mensagem permitia reutilizar um ID lógico. | Adicionado contador monotônico de IDs locais na sessão. | Teste `local_message_ids_do_not_reuse_deleted_ids` passou. |
| P2 | Navegação de favoritos ignorava erros de seleção. | Resultados de `select_guild` e `select_channel` eram descartados. | A navegação agora é sequencial e transacional do ponto de vista da UI, reportando a falha. | Check, testes e revisão de diff passaram. |
| P3 | Setas de histórico não navegavam de fato: `Up` sempre ia ao último e `Down` apenas limpava. | Não havia cursor persistente de histórico. | Adicionado `history_cursor`, com navegação para cima/baixo e reset ao editar a entrada. | Teste `command_history_moves_up_and_down` passou. |
| P2 | `visible_messages` caía silenciosamente nas mensagens do canal quando o índice de tópico era inválido, enquanto a API mutável retornava `None`. | Fallback inconsistente entre leitura e mutação. | Contexto de tópico inválido agora resulta em lista vazia, sem mostrar ou mapear mensagens do canal errado. | Teste `invalid_topic_context_does_not_fall_back_to_channel_messages` passou. |
| P2 | `!fav + GUILD #CHANNEL extra` aceitava e descartava argumentos extras. | O parser juntava todos os tokens e a aplicação usava somente os dois primeiros. | A aridade agora é estrita; argumentos extras produzem `Command::Invalid`. | Novo caso em `malformed_commands_are_rejected` passou. |
| P2 | `!perms` afirmava permissões genéricas como `OK` mesmo em sessão mockada e canal somente leitura. | Saída hardcoded sem fonte de verdade suficiente. | A saída agora marca capacidades como `SIMULADO`, `SIMULADAS` ou `(mock)` e deriva envio/criação do campo disponível. | Revisão estática; não há autorização real no mock. |
| P2 | `src/discord/events.rs` era um classificador heurístico não utilizado, baseado em `Debug` de eventos. | Código plausível, mas sem contrato tipado nem consumidor. | Arquivo e declaração de módulo foram removidos para não sugerir maturidade inexistente na integração. | `cargo check`, testes e Clippy passaram após a remoção. |
| P2 | Arquivos vazios de módulos não referenciados permaneciam no repositório. | O scaffold inicial criou caminhos sem implementação nem declaração de módulo. | Removidos arquivos vazios de `commands`, `models`, `parser`, `ui`, `markdown` e `unicode`; o código efetivo permanece nos módulos utilizados. | `find src -type f -empty` não retornou arquivos. |
| P2 | O evento Twilight tinha variante grande inline. | `GatewayEvent::Discord(Event)` armazenava um evento grande diretamente no enum. | Alterado para `GatewayEvent::Discord(Box<Event>)`. | `cargo clippy --all-targets --all-features -- -D warnings` passou. |
| P2 | O binário e os módulos compartilhavam uma árvore privada, gerando warnings de código morto. | Não havia `lib.rs`; o núcleo era compilado apenas como detalhes do binário. | Adicionado `src/lib.rs`; `main.rs` virou entrypoint mínimo que consome a biblioteca. | Check, testes e Clippy passaram sem warnings. |
| P2 | Conteúdo externo podia carregar sequências ANSI/OSC diretamente para a renderização textual. | `render_markdown` preservava controles recebidos antes de aplicar estilos. | Controles de terminal externos agora são removidos; ANSI é produzido apenas pela própria estilização Markdown. | Teste `strips_external_terminal_escape_sequences` passou. |
| P3 | Falha ao inicializar logging era descartada com `.ok()`. | O entrypoint não informava por que observabilidade poderia estar indisponível. | A falha agora é reportada em `stderr` sem impedir o início. | Check, testes e Clippy passaram. |

## Segurança

| Severidade | Problema | Arquivo/local | Impacto | Correção/estado | Validação |
| --- | --- | --- | --- | --- | --- |
| P1 | Configuração inválida podia ser aceita como vazia. | `src/app.rs`, inicialização | Poderia ocultar perda de credencial ou estado e iniciar um cliente em estado incorreto. | Corrigido com propagação de erro. | `cargo check`, `cargo test`; caso de arquivo inválido não foi executado em ambiente temporário. |
| P2 | Falha em aplicar permissões privadas era silenciosa. | `src/config.rs`, `set_private_permissions` | O token poderia ficar em arquivo com permissões inadequadas sem aviso. | `set_private_permissions` agora retorna erro; Unix usa modo `0600`. | Revisão estática; permissões em Windows não foram validadas. |
| P2 | Token não possui fluxo de entrada real na TUI. | `src/app.rs`, `src/discord/*` | O cliente ainda não autentica pela experiência final; não há risco de fingir autenticação, mas a funcionalidade está incompleta. | Mantido explícito como limitação da fase mock. | Nenhum token real foi usado. |
| P3 | Não foram encontrados secrets hardcoded, comandos de shell, banco, uploads ou endpoints HTTP próprios. | Repositório completo | Reduz superfície de injection, SSRF, SQLi, XSS e path traversal nesta fase. | Nenhuma mudança necessária. | Busca estática por padrões sensíveis e revisão dos módulos. |
| P2 | O Gateway usa `tokio::spawn` sem handle de cancelamento e ainda não é consumido pela UI. | `src/discord/mod.rs` | Task pode sobreviver até o runtime terminar e eventos podem acumular quando o receiver não é consumido. | Não foi ativada a integração nesta auditoria; permanece dívida técnica documentada. | CONFIRMADO por inspeção; não foi testado contra Discord real. |

A auditoria de dependências foi executada com `cargo audit`. O lockfile anterior apresentava `paste 1.0.15` não mantido e `lru 0.12.5` com duas advisories de soundness [1] [2]. A atualização de Ratatui para `0.30.2` resolveu a cadeia transitiva observada; a auditoria final terminou sem advisories listadas.

## Performance

| Problema | Impacto esperado | Mudança | Como validar |
| --- | --- | --- | --- |
| Variante grande de evento no canal assíncrono | Cópias maiores e maior footprint do enum. | `Box<Event>` em `GatewayEvent`. | Clippy confirmou a remoção do diagnóstico; benchmark não foi executado. |
| Cache de mensagens sem caminho de uso claro | Risco de política inconsistente. | Mantido apenas `recent_refs`, usado na renderização; limite padrão continua em 50 mensagens. | Check e revisão estática. |
| Histórico persistido potencialmente ilimitado | Crescimento indefinido do TOML. | Limite de 200 entradas mantido e documentado no comportamento. | Revisão do fluxo `submit`; benchmark de disco não executado. |
| Redraw e rede | A TUI usa polling de 100 ms; a integração real ainda não conecta chamadas REST ao loop. | Não foi feita micro-otimização sem medir. | Análise estática; profiling real é **INCERTO** sem fluxo Discord ativo. |

Não há benchmark antes/depois. Portanto, nenhuma melhoria numérica de CPU, memória ou latência é declarada.

## Arquitetura e manutenção

| Problema | Causa | Mudança | Trade-off |
| --- | --- | --- | --- |
| Núcleo acoplado ao binário e warnings de itens aparentemente mortos. | Ausência de `lib.rs`. | `src/lib.rs` exporta módulos; `main.rs` apenas inicializa logging e TUI. | A API do crate fica mais exposta internamente, mas a testabilidade melhora. |
| Scaffold com arquivos vazios. | Estrutura criada antes da implementação real. | Remoção de arquivos não referenciados. | A estrutura sugerida pela especificação não é mantida literalmente onde não há implementação. Isso evita placeholders falsos. |
| Estado inválido tratado como impossível. | Método mutável assumia invariantes não garantidas. | Retorno `Option` e tratamento nos chamadores. | Mais propagação explícita de estados ausentes, porém sem panic operacional. |
| Parser e execução misturavam erro de entrada com ação. | Enum não possuía variante de erro. | `Command::Invalid(String)` e testes específicos. | Mensagens de uso ficam no parser; regras de negócio continuam no app. |

## Bugs e regressões cobertos por teste

Os testes de parser cobrem escape universal, prefixos oficiais, filtros de pesquisa, aridade e comandos malformados. Os testes de sessão cobrem ausência de contexto, preservação do alvo de resposta após falha de permissão, contexto de tópico inválido e não reutilização de IDs locais após remoção. O teste de aplicação cobre histórico, filtros ainda não implementados e rotulagem de permissões mockadas. Os testes Markdown cobrem sanitização de terminal e estilização. O conjunto final possui **13 testes unitários aprovados**.

Ainda não há testes automatizados para o loop de eventos da TUI, persistência em filesystem com permissões reais, REST/Gateway contra Discord, reconexão, rate limits, busca temporal real, Markdown aninhado ou redimensionamento visual.

## UI/UX

A restauração do terminal foi fortalecida com `TerminalGuard`, que desabilita raw mode e sai da tela alternativa em `Drop`, inclusive quando a inicialização ou o loop falham. A navegação de histórico foi corrigida. A distinção entre sucesso local/mock e operação remota foi explicitada para reduzir falsa expectativa do usuário.

O terminal continua sendo um componente interativo que não foi validado visualmente em Windows, terminais monocromáticos, terminais sem suporte a UTF-8, larguras extremas ou leitores de tela. Essas validações permanecem **INCERTAS**. Não há frontend web, mobile, HTML, CSS ou fluxo aplicável de CORS/CSRF/XSS.

## Inventário de alterações

| Tipo | Alterações relevantes |
| --- | --- |
| **ADDED** | `src/lib.rs`, `AUDIT_REPORT.md`. |
| **MODIFIED** | `Cargo.toml`, `Cargo.lock`, `src/app.rs`, `src/cache.rs`, `src/config.rs`, `src/discord/gateway.rs`, `src/discord/mod.rs`, `src/main.rs`, `src/markdown/mod.rs`, `src/models/mod.rs`, `src/parser/mod.rs`, `src/session.rs`, `src/ui/mod.rs`. |
| **REMOVED** | `src/discord/events.rs`, o classificador heurístico não utilizado, e arquivos vazios e não referenciados em `src/commands`, `src/markdown`, `src/models`, `src/parser`, `src/ui` e `src/unicode`. |
| **RENAMED** | Nenhum. |

## Validação final

| Verificação | Resultado |
| --- | --- |
| `cargo fmt --all` | PASS nas rodadas executadas. |
| `cargo fmt --all -- --check` | PASS após o relatório final. |
| `cargo check` | PASS após as alterações. |
| `cargo test` | PASS — 13 testes unitários. |
| `cargo clippy --all-targets --all-features -- -D warnings` | PASS após a separação biblioteca/binário. |
| `cargo audit` | PASS — 0 advisories listadas no lockfile final. |
| Integração Discord real | NOT_RUN — requer token e servidor autorizados. |
| E2E TUI em terminal real | NOT_RUN. |
| Benchmark CPU/memória/latência | NOT_RUN. |
| Teste Windows/macOS | NOT_RUN. |

## Problemas não resolvidos e dívida técnica

| Prioridade | Problema | Motivo de não correção nesta rodada | Risco | Próximo passo |
| --- | --- | --- | --- | --- |
| Crítica de produto | TUI ainda usa `Session::mock()` e não carrega dados reais do Discord. | A ativação da integração muda o escopo de fundação para a Fase 2 e exige contrato de eventos, token real e testes de integração autorizados. | O executável não cumpre ainda o objetivo operacional completo. | Implementar `Session` a partir de READY/GUILD/CHANNEL/MESSAGE e consumir o receiver do Gateway com cancelamento e backpressure. |
| Alta | REST não está conectado às ações da TUI. | Requer fluxo assíncrono não bloqueante, conversão de modelos e tratamento de rate limits. | Ações aparentam apenas estado local; isso agora está explicitado. | Criar command executor assíncrono com timeout, retry limitado e confirmação por evento. |
| Alta | Reconexão de alto nível e resume não são coordenados pela aplicação. | Twilight tem o shard, mas a sessão não sincroniza estado perdido. | Estado stale ou eventos perdidos em queda de conexão. | Implementar máquina de conexão e `!att`/resync idempotente. |
| Média | Markdown é substituição textual, não parser estrutural. | Não era o foco imediato da auditoria e exige testes de casos aninhados. | Renderização incorreta de conteúdo Discord complexo. | Criar parser/renderer com testes de nesting, code blocks, links e Unicode. |
| Média | Persistência não possui teste de corrupção, concorrência ou filesystem read-only. | Teste exigiria isolamento da localização de configuração. | Falhas de operação não cobertas automaticamente. | Injetar caminho de configuração e adicionar testes com diretório temporário. |
| Baixa | Não há CI/CD, benchmark ou matriz de terminais. | O repositório não possuía pipeline nem ambiente adicional configurado. | Regressões podem escapar fora do Linux local. | Adicionar CI com fmt, check, test, clippy, audit e builds multiplataforma. |

## Autocrítica da implementação

A principal decisão potencialmente incompleta foi corrigir e documentar a base mockada sem ativar o Discord real. Isso é tecnicamente honesto e evita uma implementação fictícia, mas deixa o objetivo de produto parcialmente atendido. A camada Twilight foi apenas compilada; não houve validação de autenticação, intents, Gateway, REST, reconexão, permissões reais ou rate limits.

Também não foi possível provar melhoria quantitativa de performance: a alteração para `Box<Event>` é sustentada por diagnóstico do Clippy e por redução estrutural do tamanho do enum, mas não por benchmark. A auditoria de UX foi estática e funcional em código; não houve captura visual em terminais com larguras, fontes ou capacidades variadas.

A cobertura de testes aumentou de 3 para 13, mas permanece concentrada em parser, sessão, Markdown e pequenos fluxos de aplicação. A segunda auditoria encontrou uma inconsistência real no relatório: ele dizia 8 testes em uma seção e 7 em outra, além de afirmar que o histórico não tinha teste depois de o teste ter sido adicionado. Essa redação foi corrigida nesta revisão. A mesma auditoria encontrou um fallback inconsistente de tópico, argumentos extras descartados, permissões mockadas apresentadas como reais, um adaptador de eventos heurístico não utilizado, risco de ANSI externo e logging silencioso; todos esses pontos foram corrigidos ou removidos. A persistência agora falha de maneira observável, porém o comportamento foi validado apenas por compilação e revisão, não por um filesystem artificialmente read-only.

## Se eu fosse o atacante

| Superfície | Trust boundary | Possível abuso | Controle existente | Risco residual |
| --- | --- | --- | --- | --- |
| Token TOML | Processo → filesystem do usuário | Leitura por outro usuário/processo local se permissões forem inadequadas. | Unix tenta impor `0600` e agora reporta falha. | Windows e ACLs externas não foram validados; token ainda não possui fluxo completo de login. |
| Parser de comandos | Entrada do operador → estado local | Inputs enormes, HEX inválido, filtros desconhecidos, seleção fora da lista. | Escape universal, aridade e validações adicionadas; listas usam índices temporários. | Limites globais de tamanho da linha e busca ainda não são explícitos. |
| Gateway/REST | Discord externo → processo | Evento inesperado, queda, backpressure ou resposta malformada. | Twilight desserializa e há canal limitado de 256 eventos. | Receiver não é consumido pela TUI; resync e cancelamento não existem. |
| Links/anexos | Mensagem Discord → terminal | Terminal escape/control sequences ou abertura automática. | Não há abertura automática; conteúdo é textual. | Sanitização específica de sequências ANSI recebidas não foi validada. |

Nenhum sistema externo foi atacado. A análise adversarial foi estática e limitada ao ambiente autorizado/local.

## Se eu fosse o usuário

A inicialização agora informa erro de configuração em vez de cair silenciosamente em defaults. Comandos inválidos mostram uso ou erro específico. Operações sobre mensagens deixam claro que são locais no modo mock. O principal ponto de confusão restante é a existência de uma camada Twilight compilável que ainda não é utilizada pela TUI; a documentação agora declara essa limitação explicitamente.

A experiência ainda pode falhar ao lidar com terminal muito estreito, Unicode especial, mensagens longas e Markdown complexo. Isso requer validação visual e casos reais do Discord.

## Se eu fosse o próximo desenvolvedor

A divisão biblioteca/binário e o relatório tornam o estado atual localizável. O próximo passo deve começar pela máquina de conexão e pelo mapeamento de eventos, não por novos comandos. É necessário definir uma fonte de verdade para guildas/canais/mensagens, supervisionar tasks, consumir o receiver com backpressure, usar timeout e retry limitado no REST, e criar testes de integração locais sem incluir tokens.

## Referências

[1]: https://rustsec.org/advisories/RUSTSEC-2024-0436 "RustSec RUSTSEC-2024-0436 — paste não mantido"
[2]: https://rustsec.org/advisories/RUSTSEC-2026-0002 "RustSec RUSTSEC-2026-0002 — lru IterMut e Stacked Borrows"
[3]: https://rustsec.org/advisories/RUSTSEC-2026-0253 "RustSec RUSTSEC-2026-0253 — lru panic safety"
