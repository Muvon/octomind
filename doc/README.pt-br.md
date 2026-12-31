# Documentação do Octomind: CLI open source de agente de código com IA

O Octomind é um agente de código com IA e runtime de agentes open source para o terminal: um binário em Rust que
funciona com o modelo que você escolher. As ferramentas vêm de servidores MCP. Estes guias mostram como instalar,
configurar e rodar o Octomind e como trabalhar no código em Rust dele. Comece com uma sessão no terminal e depois passe
para automação, integrações e desenvolvimento.

## Comece aqui

Instale o binário e entre na sua conta do Octomind. A configuração padrão obtém os modelos do hub do Octomind:

```bash
curl -fsSL https://octomind.run/install.sh | bash
octomind login
octomind
```

`octomind login` pede que você confirme um código no navegador e na CLI, depois salva a chave do hub no `config/.env` do
próprio Octomind e as credenciais da sua conta em `config/auth.json`. Ele não muda sua seleção de modelo. Configurações novas usam
`assistant` como agente padrão e `octohub:auto` como nome do modelo. Veja
[Instalação](usage/01-installation.pt-br.md) e [Início rápido](usage/02-quickstart.pt-br.md) para a configuração completa.

## Configurar

Antes de adicionar papéis ou ferramentas, olhe sua configuração e verifique se há erros:

```bash
octomind config --show
octomind config --validate
```

A configuração padrão fica em `~/.local/share/octomind/config/` no Linux/macOS e em `%LOCALAPPDATA%/octomind/config/` no
Windows. Defina `OCTOMIND_DATA_DIR` para guardar todos os dados do Octomind em outra pasta:

```bash
OCTOMIND_DATA_DIR="$PWD/.octomind-data" octomind config --show
```

Use [Configuração](usage/03-configuration.pt-br.md) para a mesclagem de arquivos e sobrescritas, ou [Provedores
de IA](usage/04-providers.pt-br.md#use-suas-próprias-chaves) para fornecer você mesmo as credenciais dos provedores.

## Operar

Crie ou retome uma sessão interativa com nome:

```bash
octomind run --name project-review
# After exiting, continue the same session:
octomind run --resume project-review
```

Dentro de uma sessão, liste os comandos e veja quais ferramentas estão ativas:

```text
/help
/mcp
/exit
```

Para automação, envie o prompt pelo stdin e escolha a saída `plain` ou `jsonl`:

```bash
printf '%s\n' 'Summarize the responsibilities of an MCP server in three sentences.' | octomind run --format plain
```

O argumento de `octomind run` é o agente a iniciar, então a mensagem vai pelo stdin. Veja [Daemon e
hooks](integration/03-daemon-and-hooks.pt-br.md) para workers persistentes e [Workflows](usage/09-workflows.pt-br.md) para execuções
de várias etapas.

## Guia de uso

| Documento | Descrição |
|----------|-------------|
| [Instalação](usage/01-installation.pt-br.md) | Configuração recomendada, instalações alternativas e autocompletar do shell |
| [Início rápido](usage/02-quickstart.pt-br.md) | Primeira sessão, comandos comuns e uso não interativo |
| [Configuração](usage/03-configuration.pt-br.md) | Locais de configuração, mesclagem, modelos, papéis e servidores MCP |
| [Provedores](usage/04-providers.pt-br.md) | Hub do Octomind, credenciais de provedores, seleção de modelo e backends de CLI locais |
| [Sessões](usage/05-sessions.pt-br.md) | Sessões interativas, persistência e entrada multimodal |
| [Papéis](usage/06-roles.pt-br.md) | Papéis, prompts, permissões e acesso a ferramentas |
| [Ferramentas MCP](usage/07-mcp-tools.pt-br.md) | Ferramentas embutidas e gerenciamento de ferramentas em execução |
| [Compressão](usage/08-compression.pt-br.md) | Compressão automática de contexto |
| [Workflows](usage/09-workflows.pt-br.md) | Fluxos de processamento de IA em várias etapas |
| [Comandos e agentes](usage/10-commands-and-layers.pt-br.md) | Comandos, agentes e prompts personalizados |
| [Saída estruturada](usage/11-structured-output.pt-br.md) | Saída em JSON Schema para automação |
| [Integração com editores](usage/12-editor-integration.pt-br.md) | Configuração de Neovim, Zed e JetBrains |
| [Aprendizado](usage/13-learning.pt-br.md) | Lições de sessões anteriores, fornecidas pelo plugin Besydr |
| [Plugin Besydr](usage/14-supervisor.pt-br.md) | Verificações de conclusão, planos e resultados de ferramenta mais curtos, fornecidos pelo plugin Besydr |
| [Skills](usage/15-skills.pt-br.md) | Skills e validadores que ativam sozinhos |
| [Eficiência de tokens](usage/16-token-efficiency.pt-br.md) | Como o Octomind mantém o contexto pequeno, e o que você pode ajustar |
| [Ferramentas locais](usage/17-local-tools.pt-br.md) | Scripts do projeto expostos como ferramentas MCP |
| [Guardrails](usage/18-guardrails.pt-br.md) | Regras do projeto que bloqueiam chamadas de ferramenta, e scripts que verificam resultados |

## Guia de integração

| Documento | Descrição |
|----------|-------------|
| [Servidor WebSocket](integration/01-websocket-server.pt-br.md) | Sessões remotas por WebSocket |
| [Protocolo ACP](integration/02-acp-protocol.pt-br.md) | Integração com o Agent Client Protocol |
| [Daemon e hooks](integration/03-daemon-and-hooks.pt-br.md) | Sessões de longa duração e ouvintes de webhook |
| [Sistema de taps](integration/04-tap-system.pt-br.md) | Registros de agentes, skills, capacidades e workflows |
| [Plugins](integration/05-plugins.pt-br.md) | Referência para escrever um plugin: eventos, efeitos e configuração |
| [Motores externos](integration/06-outside-engines.pt-br.md) | Um cliente para Claude Code, Codex, Antigravity, OpenCode e Pi |
| [Entrar com o Octomind](integration/07-login-with-octomind.pt-br.md) | Deixe as pessoas entrarem no seu site com a conta do Octomind delas |

## Casos de uso

| Documento | Descrição |
|----------|-------------|
| [Code review em CI/CD](use-cases/01-ci-cd-code-review.pt-br.md) | Revisão automatizada com saída estruturada |
| [Agente orientado a eventos](use-cases/02-event-driven-agent.pt-br.md) | Sessões daemon acionadas por webhooks |
| [Workflow personalizado](use-cases/03-custom-development-workflow.pt-br.md) | Workflows de desenvolvimento em vários estágios |
| [Painel web](use-cases/04-web-dashboard-integration.pt-br.md) | Incorporar sessões por WebSocket |
| [Delegação multiagente](use-cases/05-multi-agent-delegation.pt-br.md) | Delegar trabalho a agentes especializados |
| [Servidores MCP dinâmicos](use-cases/06-dynamic-mcp-servers.pt-br.md) | Configuração de servidores de ferramentas em execução |
| [Tarefas agendadas](use-cases/07-scheduled-tasks.pt-br.md) | Mensagens programadas e trabalho recorrente |
| [Desenvolvimento de longa duração](use-cases/08-long-running-development.pt-br.md) | Sessões nomeadas e fluxos de retomada |
| [Hooks personalizados](use-cases/09-custom-hooks.pt-br.md) | Integração com webhooks via scripts |
| [Agente seguro: sandbox e guardrails](use-cases/10-safe-agent-sandbox-and-guardrails.pt-br.md) | Bloquear comandos destrutivos e verificar o trabalho do agente |
| [Gasto de IA previsível](use-cases/11-keep-ai-spend-predictable.pt-br.md) | Pontos de controle de gasto, modelos por papel e relatórios de uso |
| [Faça “pronto” significar pronto](use-cases/12-make-done-mean-done.pt-br.md) | Verificação de conclusão, checagens de plano e um validador de testes |
| [Convenções do projeto via skills](use-cases/13-teach-project-conventions-with-skills.pt-br.md) | Skills que ativam sozinhas e validadores de convenções |
| [Aprender com sessões anteriores](use-cases/14-learn-from-past-sessions.pt-br.md) | Levar correções para a próxima sessão |
| [Scripts do projeto como ferramentas](use-cases/15-expose-project-scripts-as-tools.pt-br.md) | Deixar o agente rodar suas checagens com ferramentas locais |
| [Criar e compartilhar um agente](use-cases/16-build-and-share-an-agent.pt-br.md) | Criar, publicar e instalar um agente de tap |
| [Entender um código desconhecido](use-cases/17-understand-an-unfamiliar-codebase.pt-br.md) | Familiarização com um repositório desconhecido a partir do código-fonte |
| [Código privado, modelos locais](use-cases/18-private-code-with-local-models.pt-br.md) | Direcionar papéis privados ao Ollama e os demais à nuvem |
| [Segunda opinião com fan-out](use-cases/19-compare-models-with-parallel-fanout.pt-br.md) | Ramos paralelos e uma etapa de juiz |
| [Pesquisa com fan-out dinâmico](use-cases/20-research-a-topic-with-dynamic-fanout.pt-br.md) | Investigações paralelas guiadas por um planejador |
| [Loop implementar–revisar–corrigir](use-cases/21-implement-review-fix-loop.pt-br.md) | Workflow em grafo limitado até a revisão passar |
| [Notas de versão do histórico do Git](use-cases/22-release-notes-from-git-history.pt-br.md) | Rascunhos simples e dados de release validados por schema |

## Guia de desenvolvimento

| Documento | Descrição |
|----------|-------------|
| [Compilar do código-fonte](dev/01-building-from-source.pt-br.md) | Configuração do Rust e builds de desenvolvimento |
| [Arquitetura](dev/02-architecture.pt-br.md) | Módulos do código e fluxos internos |
| [Desenvolvimento de servidores MCP](dev/03-mcp-server-development.pt-br.md) | Criar servidores MCP para o Octomind |
| [Benchmark de aprendizado](dev/05-learning-benchmark.pt-br.md) | O que aconteceu com o benchmark de aprendizado agora que o Besydr faz o aprendizado |
| [Adicionar um motor](dev/06-adding-an-engine.pt-br.md) | Conectar outro programa de programação capaz de executar uma sessão |

## Perguntas comuns

Se o shell não encontrar o binário depois da instalação padrão, adicione o diretório do instalador ao path do shell
atual:

```bash
export PATH="$HOME/.local/bin:$PATH"
octomind --version
```

Se o login não conseguir abrir um navegador local, imprima a URL:

```bash
octomind login --no-browser
```

Se um comando com pipe travar, garanta que o produtor feche o stdin; o Octomind lê o prompt completo antes de começar. Para
erros de configuração e credenciais, comece com `octomind config --validate` acima e os guias abaixo.

## Solução de problemas e referência

| Documento | Descrição |
|----------|-------------|
| [Problemas comuns](troubleshooting/01-common-issues.pt-br.md) | Problemas de instalação, configuração, provedor e sessão |
| [Guia de migração](troubleshooting/02-migration-guide.pt-br.md) | Atualizar configurações antigas |
| [Referência da CLI](reference/01-cli-reference.pt-br.md) | Subcomandos e flags da CLI |
| [Comandos de sessão](reference/02-session-commands.pt-br.md) | Comandos interativos com barra |
| [Referência de configuração](reference/03-config-reference.pt-br.md) | Campos de configuração e padrões |
| [Variáveis de ambiente](reference/04-environment-variables.pt-br.md) | Credenciais, sobrescritas e variáveis de execução |

## Veja também

- [Arquitetura](dev/02-architecture.pt-br.md)
- [Referência da CLI](reference/01-cli-reference.pt-br.md)
- [Problemas comuns](troubleshooting/01-common-issues.pt-br.md)
- [Repositório no GitHub](https://github.com/muvon/octomind)
- [Issues](https://github.com/muvon/octomind/issues)
- [Discussões](https://github.com/muvon/octomind/discussions)
- [Biblioteca de provedores](https://github.com/muvon/octolib)
- [Gateway OctoHub](https://github.com/Muvon/octohub)
