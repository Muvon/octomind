<div align="center">
  <a href="https://octomind.run">
    <img src="assets/logo.svg" width="560" alt="Octomind, o agente de código aberto para programar com IA" />
  </a>

  <h3>O agente de código aberto para programar com IA que gasta menos tokens.</h3>

  [![CI](https://github.com/Muvon/octomind/actions/workflows/ci.yml/badge.svg)](https://github.com/Muvon/octomind/actions/workflows/ci.yml)
  [![Crates.io](https://img.shields.io/crates/v/octomind?style=flat-square&color=7c3aed)](https://crates.io/crates/octomind)
  [![Coverage](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Fmuvon%2Foctomind%2Fbadges%2Fcoverage.json&style=flat-square)](https://github.com/muvon/octomind/actions/workflows/ci.yml)
  [![License](https://img.shields.io/badge/license-Apache%202.0-7c3aed?style=flat-square)](LICENSE)
  [![Stars](https://img.shields.io/github/stars/muvon/octomind?style=flat-square&color=7c3aed)](https://github.com/muvon/octomind/stargazers)

  [Site](https://octomind.run) · [Documentação](https://octomind.run/docs/) · [Registro de taps](https://github.com/muvon/octomind-tap) · [Benchmarks](#benchmarks) · [Issues](https://github.com/muvon/octomind/issues)

  <a href="README.md">English</a> |
  <a href="README.de.md">Deutsch</a> |
  <a href="README.es.md">Español</a> |
  <a href="README.fr.md">Français</a> |
  <a href="README.ja.md">日本語</a> |
  <a href="README.ko.md">한국어</a> |
  <a href="README.pt-br.md">Português (Brasil)</a> |
  <a href="README.ru.md">Русский</a> |
  <a href="README.zh-cn.md">简体中文</a> |
  <a href="README.zh-tw.md">繁體中文</a>
</div>

---

O Octomind lê e edita o seu código e executa comandos e testes, no seu terminal ou no CI. Com o mesmo modelo, gpt-6.3-astra, ele usou 1.6M de tokens por tarefa resolvida. O Codex CLI usou 2.9M, o Pi 3.1M e o [Freehand](https://github.com/microsoft/FreeHand), agente de uma única ferramenta da Microsoft, 1.7M. Cada um resolveu de 53 a 56 de 65 execuções de tarefas independentes, em que o agente recebe um único pedido. O Octomind é nosso e nós mesmos rodamos o teste, e [todas as rodadas estão publicadas](#octomind-vs-codex-cli-freehand-e-pi-no-mesmo-modelo).

<p align="center">
  <a href="https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/BENCHMARK.md#gold--13-one-shots--2-long-run-sequences">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="assets/bench-tokens-dark.svg">
      <img src="assets/bench-tokens-light.svg" width="100%" alt="Octomind vs Codex CLI, Freehand e Pi no mesmo modelo, suíte GOLD do octobench, 5 rodadas por cliente. gpt-6.1-sol: tarefas independentes resolvidas 38 de 65 nos dois, tokens por acerto 3.4M no Codex CLI e 2.2M no Octomind, custo por acerto US$ 0,59 e US$ 0,45. gpt-6.2-astra: resolvidas 56 de 65 no Codex CLI e 53 de 65 no Octomind, tokens por acerto 3.0M e 1.5M, custo por acerto US$ 1,85 e US$ 1,15. gpt-6.3-astra: resolvidas 54 de 65 no Freehand e no Octomind, tokens por acerto 1.7M no Freehand e 1.6M no Octomind, custo por acerto US$ 1,44 e US$ 1,36. O Pi resolveu 56 de 65 e o Codex CLI 53 de 65, tokens por acerto 3.1M e 2.9M, custo por acerto US$ 1,88 e US$ 1,81">
    </picture>
  </a>
</p>

O gráfico mostra os três modelos que testamos. O Octomind usou cerca de um terço menos tokens por resolução que o Codex CLI no gpt-6.1-sol, e cerca da metade no gpt-6.2-astra. As diferenças em tarefas resolvidas são pequenas demais para apontar um vencedor.

O Octomind intervém em três momentos:

- **O contexto está enchendo.** As mensagens mais antigas são substituídas por um resumo, e o agente pode trazer as originais de volta, palavra por palavra. [Compressão](doc/usage/08-compression.pt-br.md)
- **Um comando viola as suas regras.** O Octomind o bloqueia antes que ele rode. Você escreve as regras num arquivo, e não há nenhuma até que você escreva. [Guardrails](#guardrails-regras-em-um-arquivo)
- **O “pronto” não está pronto de verdade.** O [Besydr](#besydr), um plugin que vem na configuração padrão, compara o trabalho com o seu pedido e manda o agente voltar se faltar algo. Ele é de código fechado e, por enquanto, grátis.

Use com o seu plano do ChatGPT, com uma chave de API da OpenAI, Anthropic, OpenRouter, DeepSeek ou outro provedor, ou com um modelo na sua própria máquina. O Octomind em si é de código aberto sob a Apache 2.0.

## Início rápido

**1. Instale** (macOS em Apple Silicon, Linux):

```bash
curl -fsSL https://raw.githubusercontent.com/muvon/octomind/master/install.sh | bash
```

Para Windows, Homebrew e outras opções, veja [Instalação](#instalação).

**2. Escolha de onde vêm os modelos.** Inicie o octomind uma vez num terminal:

```bash
octomind
```

Antes de gravar uma configuração, a primeira execução interativa pergunta de onde obter os modelos:

- **Octomind hub** (recomendado): nosso serviço pago de modelos. Um único login pelo navegador, `auto` escolhe um modelo para cada trabalho, pago com créditos que você compra.
- **Seu próprio provedor**: OpenRouter, OpenAI, Anthropic, DeepSeek, Ollama Cloud e todos os outros provedores que o octomind suporta. O Octomind pede a chave com entrada oculta, salva no próprio `.env` (que só você pode ler) e lista os modelos do provedor para você escolher. Um modelo pode atender tanto o agente principal quanto a compressão, ou você escolhe cada um.
- **Seu plano do ChatGPT**: escolha `chatgpt` e faça login pelo navegador. Não precisa de chave de API.
- **Neste computador**: escolha `local` para qualquer servidor de modelos que você rode. Não precisa de chave e lista os modelos que esse servidor tem. O endereço padrão é `localhost:11434`, o que o Ollama usa; defina `LOCAL_API_URL` para outro servidor.
- **Pular**: mantém os padrões incluídos (`octohub:auto`).

Rode `octomind configure` para mudar isso depois. Scripts, entrada via pipe e execuções com `--format` nunca veem essa pergunta; usam a configuração padrão. O [Besydr](#besydr), o programa que confere o trabalho do agente, usa dois modelos próprios. Os dois são `octohub:auto` por padrão, o que exige login no hub. Se você escolher o seu próprio provedor, rode `octomind configure` de novo depois da primeira sessão: até lá o Octomind já baixou o Besydr, e a configuração oferece definir os modelos dele.

**3. Rode um agente** no seu projeto:

```bash
cd ~/your/project
octomind run developer
```

Agora você está numa sessão com o agente `developer`. Digite o que você quer que seja feito. Ele lê o seu código e executa comandos sem perguntar antes. Na primeira vez que você roda um agente, ele pode instalar as ferramentas dele e pedir credenciais. A interface é um simples prompt de linha com saída em Markdown, então também funciona por SSH, no `tmux` e nos logs de CI.

> O `developer` vem do [`muvon/tap`](https://github.com/muvon/octomind-tap), o tap padrão (um repositório git compartilhado de agentes), não da sua configuração local. Sem um nome, o `octomind run` inicia o `default` da sua configuração: `assistant`, um assistente geral. Um papel na sua configuração com o mesmo nome de um agente do tap tem prioridade sobre o agente do tap.

<p align="center">
  <a href="examples/fix-a-bug">
    <img src="examples/fix-a-bug/demo.gif" width="720" alt="O Octomind corrige o bug de intervalos aninhados, passa nos sete testes e deixa o arquivo de testes sem alterações">
  </a>
</p>

A [demonstração gravada de correção de bug](examples/fix-a-bug): dois testes falhando, uma correção feita pelo agente e uma nova execução independente dos testes.

## Padrões que vale a pena conhecer

- **Ele não pergunta antes de rodar um comando.** Até você escrever [regras](#guardrails-regras-em-um-arquivo), um agente pode fazer tudo o que as ferramentas dele permitirem. No macOS e no Linux, `--sandbox` bloqueia escritas fora do seu projeto, exceto em alguns caminhos como `~/.local/share` e pastas temporárias. No Linux, isso exige um kernel com Landlock (5.13 ou mais recente); sem ele, nada é bloqueado. O sandbox não bloqueia o acesso à rede nem a maior parte das leituras. `--readonly` inicia um agente que só pode usar ferramentas marcadas como somente leitura.
- **Não há limite de gastos até você definir um.** `max_request_spending_threshold` limita um pedido, e `max_session_spending_threshold` limita a sessão inteira, ambos em dólares americanos. No limite do pedido, o pedido para. No limite da sessão, uma sessão no terminal pergunta se deve continuar. Uma execução não interativa para com código de saída 75 em qualquer um dos limites.
- **Uma parte é de código fechado.** O Octomind baixa o [Besydr](#besydr) no primeiro uso. Defina `enabled = false` na entrada dele na configuração para rodar sem ele.
- **Os relatórios de uso vêm ligados.** Eles nunca incluem o seu código nem os seus prompts. [O que é enviado e como desligar](#telemetria).

## Como funciona

O diagrama acompanha um turno, da sua mensagem até a resposta: o que o modelo chega a ver, como ele roda ferramentas, quando o turno pode terminar e o que a sessão seguinte lembra. O Octomind, à esquerda, executa o loop. O [Besydr](https://besydr.com), à direita, é consultado em cinco pontos dele.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/how-it-works-dark.svg">
  <img src="assets/how-it-works-light.svg" width="100%" alt="Duas raias. O Octomind (código aberto) executa o loop do agente: prompt, montagem do contexto (AGENTS.md e skills, compressão), modelo, loop de ferramentas (guards, ferramentas MCP, hooks, parada por repetição), fim do turno, validadores, resposta. O Besydr (código fechado, grátis com o Octomind, besydr.com) responde a cinco eventos desse loop: a cada prompt ele acrescenta as lições que se aplicam e as regras permanentes, antes das ferramentas pode recusar uma chamada, depois das ferramentas condensa resultados grandes e adiciona notas sobre o loop, quando o modelo diz que terminou ele roda a verificação de conclusão, e no /done ou na saída aprende lições que sessões posteriores relembram">
</picture>

- **O que o modelo vê** é montado uma vez por mensagem do usuário, não a cada rodada de ferramentas: `AGENTS.md`, as skills cujas regras combinam com o prompt (pastas `SKILL.md` padrão) e os pacotes de ferramentas de que essas skills precisam (eles iniciam os próprios servidores MCP sob demanda). O Besydr acrescenta as poucas lições passadas que se aplicam e as suas regras permanentes. [Skills](doc/usage/15-skills.pt-br.md) · [Aprendizado](doc/usage/13-learning.pt-br.md)
- **A compressão** substitui os turnos antigos por um resumo quando a conversa fica longa, e mantém a tarefa e as suas últimas mensagens. As mensagens originais ficam no histórico arquivado da sessão, e o resumo diz de qual bloco dele veio cada parte. O agente pode trazer qualquer bloco de volta, palavra por palavra, com a ferramenta `recall`. Ele chega como um resultado de ferramenta normal, então as mensagens anteriores não mudam e o cache de prompt continua válido. [Compressão](doc/usage/08-compression.pt-br.md)
- **Guards, hooks e validadores** são regras em `.agents/guardrails.toml` e os scripts que elas chamam. Nenhum modelo decide se elas se aplicam, e elas rodam antes das verificações do Besydr. [Guardrails](doc/usage/18-guardrails.pt-br.md)
- **Rodadas de ferramentas repetidas** encerram o turno com um aviso quando `max_identical_rounds` (padrão 10) rodadas idênticas seguidas já rodaram. O Octomind faz isso sozinho, com ou sem o Besydr.

### Besydr

O [Besydr](https://besydr.com) planeja o trabalho, confere o resultado e aprende com ele. É um programa separado, de código fechado, e por enquanto é grátis com o Octomind. O Octomind em si é de código aberto (Apache 2.0) e executa o loop do agente, as ferramentas e os guardrails.

O Octomind roda o Besydr como plugin. Em pontos fixos do loop, o Octomind envia um evento a ele, espera a resposta e a aplica:

| Quando | O que o Besydr faz |
|---|---|
| A cada prompt | Acrescenta ao que o modelo vê as poucas lições passadas que se aplicam e as suas regras permanentes |
| Antes das chamadas de ferramentas | Confere a rodada de chamadas e recusa uma só quando confirma um conflito |
| Depois das chamadas de ferramentas | Corta um resultado grande demais até as linhas de que a tarefa precisa, e acrescenta uma nota quando as rodadas se repetem ou não trazem nada novo |
| O modelo diz que terminou | Confere o trabalho contra uma checklist montada a partir do seu pedido; lacunas mandam o agente de volta ao trabalho |
| `/done` ou fim da sessão | Extrai lições da sessão nas suas próprias palavras; sessões posteriores relembram as que se aplicam |

O Besydr também cria e avança o plano que `/plan` mostra. Uma configuração nova já lista o Besydr, e o Octomind o baixa no primeiro uso; depois um único servidor Besydr atende todas as suas sessões. Ele usa dois modelos próprios, `octohub:auto` por padrão, que exigem login no hub; se você escolher o seu próprio provedor, `octomind configure` oferece defini-los. Defina `enabled = false` na entrada dele para rodar um loop de agente simples sem ele. [Como o Octomind roda o Besydr](doc/usage/14-supervisor.pt-br.md) · [Protocolo de plugins](doc/integration/05-plugins.pt-br.md) · [Aprendizado](doc/usage/13-learning.pt-br.md) · [Documentação do Besydr](https://besydr.com/docs)

## Guardrails: regras em um arquivo

Coloque um `.agents/guardrails.toml` no seu repositório, e o Octomind aplica as regras dele a toda sessão que você iniciar ali. Não há código para compilar nem plugin para instalar. Ninguém precisa clicar em nada, então as regras também funcionam no CI, num daemon e em execuções agendadas.

```toml
# Bloqueia um tipo de comando antes que ele rode
[[guard]]
match   = "shell(command=^rm\\s+-rf?)"
message = "rm -rf blocked."

# Bloqueia um push até o agente ter rodado git status nesta sessão
[[guard]]
match   = "shell(command=git push)"
when    = ["-shell(command=git status)"]
message = "Rode git status e revise as mudanças antes de fazer push."
```

| Camada | Quando roda | O que faz |
|---|---|---|
| **Guards** | Antes de uma chamada de ferramenta | Bloqueiam uma chamada pela capacidade (o tipo de ferramenta, como `shell`), pelos argumentos (regex) e pelo que já rodou na sessão. O agente recebe a sua mensagem em vez de um resultado. |
| **Hooks** | Depois do resultado de uma ferramenta | Rodam o seu script. Se ele sair com código diferente de zero, o agente recebe o stdout dele como mensagem e pode corrigir um erro de lint ou formatação no mesmo turno. |
| **Validadores** | Depois de um turno | Rodam o seu script quando o agente termina. Se ele sair com código diferente de zero, o agente recebe o stdout dele e começa outro turno, então ninguém precisa aprovar a mudança à mão. |

Se você conhece os hooks do Claude Code: um guard é uma negação `PreToolUse` escrita em TOML, sem script. Os hooks desta tabela correspondem a `PostToolUse`, e os validadores correspondem a `Stop`.

Exemplos de scripts de hooks e validadores: [guia de guardrails](doc/usage/18-guardrails.pt-br.md).

## Onde ele roda

Há cinco formas de iniciá-lo. Seus papéis, ferramentas e guardrails funcionam do mesmo jeito em todas.

| Interface | Use para | Documentação |
|---|---|---|
| CLI interativa | Trabalho diário, qualquer área | [Sessões](doc/usage/05-sessions.pt-br.md) |
| Não interativa (`--format plain` / `jsonl`) | CI, scripts, tarefas agendadas | [Referência da CLI](doc/reference/01-cli-reference.pt-br.md) |
| Daemon + `send` | Agentes em segundo plano, monitoramento contínuo | [Daemon e hooks](doc/integration/03-daemon-and-hooks.pt-br.md) |
| WebSocket (`octomind server`) | Plugins de IDE, painéis, integrações | [Servidor WebSocket](doc/integration/01-websocket-server.pt-br.md) |
| ACP (`octomind acp`) | O agente dentro do Zed, JetBrains, VS Code, Neovim ou qualquer editor com ACP | [Protocolo ACP](doc/integration/02-acp-protocol.pt-br.md) |

```bash
# Interativo
octomind run developer

# Não interativo: CI, scripts, automação
echo "Explain the auth module" | octomind run developer --format plain

# Daemon: mantenha-o vivo e converse com ele de outro terminal
echo "watch the build" | octomind run --name watcher --daemon --format jsonl
octomind send --name watcher "run the test suite"
```

Precisa de resultados legíveis por máquina? Passe `--schema schema.json` para restringir a resposta final a um JSON Schema (exige um modelo com suporte a saída estruturada). Veja [Saída estruturada](doc/usage/11-structured-output.pt-br.md).

## Recursos

| Recurso | O que você ganha | Saiba mais |
|---|---|---|
| **Agentes e taps** | Agentes empacotados com modelo, prompt, servidores MCP e permissões; instalam as dependências das ferramentas no primeiro uso | [Sistema de taps](doc/integration/04-tap-system.pt-br.md) |
| **Modelos** | O Octomind hub, o seu plano do ChatGPT, a sua própria chave de API ou um modelo local; um diferente para cada papel, se você quiser | [Provedores e modelos](doc/usage/04-providers.pt-br.md) |
| **Papéis** | Modelo, system prompt e ferramentas por papel | [Papéis](doc/usage/06-roles.pt-br.md) |
| **Workflows** | Pipelines de várias etapas, cada etapa com seu próprio modelo e conjunto de ferramentas | [Workflows](doc/usage/09-workflows.pt-br.md) |
| **Cliente MCP** | Servidores stdio e Streamable HTTP, com OAuth; ative ou desative servidores no meio da sessão | [Ferramentas MCP](doc/usage/07-mcp-tools.pt-br.md) |
| **Agent Skills** | Skills `SKILL.md` padrão do namespace do tap da sessão, do `.agents/skills/` do projeto e de `~/.agents/skills/`, nessa ordem. Ativam sob demanda, então o seu contexto continua pequeno | [Skills](doc/usage/15-skills.pt-br.md) |
| **Ferramentas locais do projeto** | Scripts executáveis em `.agents/tools/` são registrados automaticamente como ferramentas | [Ferramentas locais](doc/usage/17-local-tools.pt-br.md) |
| **Plugins e `AGENTS.md`** | Agent Plugins (`plugin.json` + skills + `mcp.json`) de taps, `.agents/plugins/` ou `~/.config/agents/plugins/`; o `AGENTS.md` do projeto é carregado no início da sessão | [Configuração](doc/usage/03-configuration.pt-br.md) |
| **Besydr** | Planeja o trabalho, confere se foi concluído, encurta saídas longas de ferramentas e guarda lições por projeto e papel | [Besydr](#besydr) |
| **Sandbox** | `--sandbox` bloqueia escritas fora do diretório de trabalho, exceto em alguns caminhos como `~/.local/share` e pastas temporárias. Usa Landlock (Linux) ou Seatbelt (macOS), e todo shell, servidor MCP e subagente o herda | [Referência de configuração](doc/reference/03-config-reference.pt-br.md) |
| **Eficiência de tokens** | Custos contados com os preços de cache de prompt, e compressão que roda quando deve economizar mais do que custa | [Eficiência de tokens](doc/usage/16-token-efficiency.pt-br.md) |

### Agentes

Um agente é um único arquivo, `agents/<name>/default.toml`. Ele contém o prompt, o modelo, os servidores MCP e as permissões de ferramentas, e você não escreve código. O conhecimento especializado vem das skills, que são carregadas quando o seu pedido combina com elas. Você compartilha agentes por meio de um [tap](doc/integration/04-tap-system.pt-br.md), um repositório git que outras pessoas podem adicionar. Um tap privado pode acrescentar as suas próprias variantes de um agente, como `acme:reviewer`.

```bash
octomind run developer            # trabalho de engenharia
octomind run doctor               # perguntas de saúde
octomind run lawyer               # perguntas jurídicas; os procedimentos de cada jurisdição são skills
OCTOMIND_SKILLS=doctor-blood-tests octomind run doctor   # pré-carrega uma skill especializada
octomind run developer --readonly # só ferramentas marcadas como somente leitura podem rodar
```

Ao rodar um agente, o Octomind baixa o arquivo dele do tap, instala os programas de que ele precisa, coleta as credenciais, inicia os servidores MCP certos e abre a sessão.

Crie e registre o seu:

```bash
octomind tap init yourteam/my-tap   # cria a estrutura, valida, faz git init e registra localmente
octomind tap yourteam/my-tap        # em outra máquina, depois de publicar no GitHub
```

O prefixo `octomind-` é adicionado automaticamente: `yourteam/my-tap` corresponde ao repositório
`yourteam/octomind-my-tap`.

## Benchmarks

Medidos no [octobench](https://github.com/Muvon/octobench), um benchmark construído a partir de pull requests mesclados em projetos de código aberto. Cada agente trabalha no repositório antes da correção; testes retidos da correção mesclada decidem se passou ou falhou. São resultados publicados, não uma medição deste checkout.

### Octomind vs Codex CLI, Freehand e Pi no mesmo modelo

A suíte GOLD do octobench tem 13 tarefas independentes e duas sequências de 15 turnos que ultrapassam a janela de contexto do modelo. Para cada modelo, o Octomind e um outro cliente rodaram a suíte cinco vezes com o mesmo esforço de raciocínio e a mesma janela de contexto, entre 8 de novembro e 27 de dezembro de 2026. O Pi e o Codex CLI também rodaram a suíte cinco vezes no gpt-6.3-astra, entre 23 e 27 de dezembro. Um acerto é uma tarefa independente aprovada ou um turno de sequência aprovado.

| Modelo | Cliente | Tarefas independentes resolvidas | Turnos de sequência aprovados | Tokens por acerto | Custo por acerto |
|---|---|---|---|---|---|
| gpt-6.1-sol | Codex CLI | 38/65 | 140/140 | 3.4M | US$ 0,59 |
| | Octomind | 38/65 | 140/140 | 2.2M | US$ 0,45 |
| gpt-6.2-astra | Codex CLI | 56/65 | 136/140 | 3.0M | US$ 1,85 |
| | Octomind | 53/65 | 134/140 | 1.5M | US$ 1,15 |
| gpt-6.3-astra | Codex CLI | 53/65 | 140/140 | 2.9M | US$ 1,81 |
| | Freehand | 54/65 | 140/140 | 1.7M | US$ 1,44 |
| | Pi | 56/65 | 140/140 | 3.1M | US$ 1,88 |
| | Octomind | 54/65 | 140/140 | 1.6M | US$ 1,36 |

- **Os mesmos acertos, menos tokens que o Codex CLI.** No gpt-6.1-sol, os dois clientes resolveram 38 de 65 tarefas independentes e todos os 140 turnos de sequência avaliados. Uma rodada usou 76.6M tokens com o Octomind e 122.4M com o Codex CLI.
- **A diferença de acertos no gpt-6.2-astra não é clara.** O Codex CLI resolveu 56 tarefas independentes e o Octomind 53; o teste pareado do octobench dá p=0,45. Uma rodada usou 54.5M tokens com o Octomind e 114.8M com o Codex CLI.
- **Perto do Freehand no gpt-6.3-astra.** Os dois resolveram 54 de 65 tarefas independentes e passaram em todos os 140 turnos de sequência avaliados. Uma rodada custou US$ 52,78 com o Octomind e US$ 55,94 com o Freehand: o total de tokens ficou próximo, mas o Freehand pagou o preço cheio de entrada por mais deles e gerou mais saída ([por que o custo difere](https://octomind.run/blog/octomind-vs-freehand)).
- **O Octomind usou menos tokens na sequência mais longa, o Freehand na maioria dos outros itens.** A sequência do DuckDB consumiu uma mediana de 16.3M tokens com o Octomind e 29.9M com o Freehand. O Freehand usou menos tokens na sequência do ESLint (2.2M contra 6.4M) e em 12 das 13 tarefas independentes. Item por item, no trabalho que os dois resolveram, o Freehand também foi mais barato (índice de custo relativo de 0,80 contra 1,11), e suas rodadas gastaram menos tempo de agente (2,8 horas contra 3,6).
- **O Pi e o Codex CLI usaram mais tokens no gpt-6.3-astra.** O [Pi](https://www.npmjs.com/package/@earendil-works/pi-coding-agent) resolveu 56 de 65 tarefas independentes e o Codex CLI 53, o que não é uma diferença clara; os dois passaram em todos os 140 turnos de sequência avaliados. Uma rodada usou 120.9M tokens com o Pi e 110.8M com o Codex CLI, quase todos leituras de cache, e levou 4,3 e 3,1 horas de tempo de agente. Uma rodada usou 63.9M tokens com o Octomind e 64.6M com o Freehand.
- **Todas as rodadas estão publicadas.** Placares: [gpt-6.1-sol](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/BENCHMARK.md#gpt-61-sol) · [gpt-6.2-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/BENCHMARK.md#gpt-62-astra) · [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/BENCHMARK.md#gpt-63-astra). Registros por rodada: Codex CLI [gpt-6.1-sol](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/codex-gpt-6.1-sol.md) · [gpt-6.2-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/codex-gpt-6.2-astra.md) · [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/codex-gpt-6.3-astra.md), Freehand [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/freehand-gpt-6.3-astra.md), Pi [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/pi-gpt-6.3-astra.md), Octomind [gpt-6.1-sol](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/octomind-gpt-6.1-sol.md) · [gpt-6.2-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/octomind-gpt-6.2-astra.md) · [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/octomind-gpt-6.3-astra.md). Como a suíte foi escolhida: [GOLD.md](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/GOLD.md).

### Quatro agentes em 25 tarefas

A execução de 30 de julho de 2026: **25 tarefas extraídas de pull requests mesclados** em Python, PHP, Rust, C++ e JavaScript, quatro agentes. Claude Code, Codex e opencode rodaram sem ajustes. O Octomind rodou com configurações ajustadas para o glm-5.2 e em um build com uma verificação extra que manda o agente voltar ao trabalho quando ele para cedo demais.

| | resolvidas | juiz Σ / 2500 | custo | tempo total |
|---|---|---|---|---|
| **octomind + glm-5.2** | **24/25** | **2264** | US$ 63,43 | 3.6h |
| claude code + claude-opus-5 | 23/25 | 2262 | US$ 81,79 | 6.7h |
| codex + gpt-5.6-sol | 21/25 | 2127 | US$ 14,86 | 1.0h |
| opencode + glm-5.2 | 19/25 | 2093 | US$ 129,54 | 3.3h |

- **O harness importa.** O opencode usou o mesmo modelo e endpoint; o octomind resolveu 24 contra 19 com cerca de metade do custo. A comparação é entre harnesses inteiros, incluindo as configurações ajustadas do octomind, não entre recursos isolados.
- **Sem cache de prompt no glm-5.2.** Ele pagou o preço cheio de entrada, enquanto o Opus cobrou ~97% das releituras de contexto a preços de cache. Mesmo assim o octomind superou o claude code em acertos, custo e tempo total. O codex foi mais barato e mais rápido, e resolveu menos tarefas.
- **Reproduzível.** Tabela por caso, artefatos e guia de reprodução: [BENCHMARK.md](https://github.com/Muvon/octobench/blob/8aa39684ff6103782aacb1bd79ea98e96e50d6cf/BENCHMARK.md). Contexto: [post no blog](https://octomind.run/blog/coding-agent-benchmark-real-prs).

## Instalação

| Método | Comando |
|---|---|
| **Script de instalação** (recomendado) | `curl -fsSL https://raw.githubusercontent.com/muvon/octomind/master/install.sh \| bash` |
| **Script de instalação** (Windows PowerShell) | `irm https://raw.githubusercontent.com/muvon/octomind/master/install.ps1 \| iex` |
| **Homebrew** (macOS) | `brew install muvon/tap/octomind` |
| **Scoop** (Windows) | `scoop bucket add muvon https://github.com/Muvon/scoop-bucket` e depois `scoop install muvon/octomind` |
| **Cargo** (Rust 1.95+) | `cargo install octomind` |
| **Docker** | `docker run --rm ghcr.io/muvon/octomind --help` |
| **A partir do código-fonte** | `git clone https://github.com/muvon/octomind.git && cd octomind && cargo build --release` |

O script de instalação detecta o seu sistema operacional e arquitetura (Linux em x86_64/aarch64, macOS em Apple Silicon) e instala em `~/.local/bin/`. Passe `--install-dir <DIR>` ou defina `OCTOMIND_INSTALL_DIR` para mudar. No Windows (x86_64/aarch64), o `install.ps1` instala em `%LOCALAPPDATA%\octomind\bin` e adiciona esse caminho ao `PATH` do seu usuário; ele também respeita `OCTOMIND_INSTALL_DIR` e `OCTOMIND_VERSION`. O `install.sh` continua funcionando no Git Bash ou no MSYS2.

**Comando não encontrado?** Adicione o diretório de instalação ao seu `PATH`:

```bash
export PATH="$HOME/.local/bin:$PATH"
```

Compilar a partir do código-fonte exige o `protoc`; veja [Compilação a partir do código-fonte](doc/dev/01-building-from-source.pt-br.md) para os pré-requisitos de cada sistema.

Verifique:

```bash
octomind --version
octomind config      # gera a configuração padrão
octomind run         # inicie sua primeira sessão
```

Autocompletar no shell: `octomind completion <bash|zsh|fish|elvish|powershell>`.

### Acesso a modelos

Rode `octomind configure` a qualquer momento para alternar entre o hub e o seu próprio provedor. Ele muda só os dois nomes de modelo (principal e compressão) e mantém o resto da sua configuração e os comentários dela. Se você escolher o seu próprio provedor e o Besydr estiver instalado, ele também oferece configurar os dois modelos do Besydr.

**Hub do Octomind**: escolha o hub em `octomind configure`, ou rode `octomind login` (você confirma um código no navegador, como no `gh auth login`). Nos dois casos, a chave do hub é salva na sua máquina. A configuração padrão já usa `octohub:auto`. [Saiba mais](https://octomind.run/hub).

**Plano do ChatGPT**: escolha `chatgpt` em `octomind configure` e faça login pelo navegador. A partir daí, o Octomind usa o seu plano em vez de uma chave de API.

**Use sua própria chave**: escolha o seu provedor em `octomind configure`. Para configurar à mão, defina a variável de ambiente do provedor (`OPENROUTER_API_KEY`, `OPENAI_API_KEY`, `ANTHROPIC_API_KEY`, `DEEPSEEK_API_KEY`, …) e coloque os modelos desse provedor na configuração. O modelo de compressão também usa `octohub:auto` por padrão, então troque os dois:

```toml
[model]
name = "anthropic:claude-sonnet-5-5"

[compression.model]
name = "anthropic:claude-haiku-5-5"
```

Detalhes de provedores e ajustes por papel: [Provedores e modelos](doc/usage/04-providers.pt-br.md).

## Configuração

A configuração fica em `~/.local/share/octomind/config/config.toml` no macOS e no Linux, e em `%LOCALAPPDATA%/octomind/config/` no Windows. Defina `OCTOMIND_DATA_DIR` para mudar a raiz dos dados.

```bash
octomind config --show       # ver a configuração atual
octomind config --validate   # validar a configuração
```

Sobrescreva qualquer valor numa única execução com `-c`:

```bash
octomind run -c max_identical_rounds=0
```

No Unix, confirme que o processo em execução é o Octomind 0.80.2 ou posterior; versões mais antigas podem encerrar ao receber SIGHUP.
Depois envie `kill -HUP <pid>` a um `octomind run`, `octomind acp` ou `octomind server` em execução para
[recarregar a configuração sem reiniciar](doc/usage/03-configuration.pt-br.md#recarregar-um-processo-em-execução-unix).

Referência completa: [Referência de configuração](doc/reference/03-config-reference.pt-br.md) · [Variáveis de ambiente](doc/reference/04-environment-variables.pt-br.md).

### Comandos de sessão

| Comando | Descrição |
|---|---|
| `/help` | Mostra todos os comandos |
| `/info` | Uso de tokens e custos |
| `/model anthropic:claude-sonnet-5-5` | Troca de modelo no meio da sessão |
| `/role developer` | Muda para um papel configurado ou um agente de tap |
| `/new Review auth` | Inicia uma sessão nova (título opcional) |
| `/done` | Força a compressão do contexto (com o plugin Besydr, também inicia a extração de lições) |
| `/exit` | Sai da sessão |

Lista completa: [Comandos de sessão](doc/reference/02-session-commands.pt-br.md).

### Telemetria

O Octomind envia relatórios de uso: quais comandos, ferramentas e modelos são usados, além de tempos, contagens de tokens, tipos de erro e o arquivo e a linha do código do Octomind onde um panic foi gerado. Os relatórios são anônimos, a menos que você esteja logado no Octomind hub; nesse caso, ficam vinculados à sua conta. Eles nunca incluem o seu código, prompts, caminhos de arquivos, argumentos de ferramentas nem valores de ambiente. A primeira execução num terminal avisa uma vez que a telemetria está ligada, e `OCTOMIND_TELEMETRY=log` imprime o conteúdo em vez de enviá-lo. Desligue de qualquer uma destas três formas:

```bash
export DO_NOT_TRACK=1          # o padrão comum entre ferramentas, respeitado primeiro
export OCTOMIND_TELEMETRY=0    # para os próximos comandos neste shell
# ou defina `telemetry = false` no config.toml
```

Lista exata de campos: [Telemetria](doc/reference/04-environment-variables.pt-br.md#telemetria).

## Documentação

| Comece aqui | Aprofunde | Integre | Referência |
|---|---|---|---|
| [Instalação](doc/usage/01-installation.pt-br.md) | [Papéis](doc/usage/06-roles.pt-br.md) | [Servidor WebSocket](doc/integration/01-websocket-server.pt-br.md) | [CLI](doc/reference/01-cli-reference.pt-br.md) |
| [Início rápido](doc/usage/02-quickstart.pt-br.md) | [Workflows](doc/usage/09-workflows.pt-br.md) | [Protocolo ACP](doc/integration/02-acp-protocol.pt-br.md) | [Configuração](doc/reference/03-config-reference.pt-br.md) |
| [Configuração](doc/usage/03-configuration.pt-br.md) | [Compressão](doc/usage/08-compression.pt-br.md) | [Daemon e hooks](doc/integration/03-daemon-and-hooks.pt-br.md) | [Comandos de sessão](doc/reference/02-session-commands.pt-br.md) |
| [Provedores e modelos](doc/usage/04-providers.pt-br.md) | [Guardrails](doc/usage/18-guardrails.pt-br.md) | [Integração com editores](doc/usage/12-editor-integration.pt-br.md) | [Variáveis de ambiente](doc/reference/04-environment-variables.pt-br.md) |

Índice completo: [doc/README.md](doc/README.pt-br.md) · Online: [octomind.run/docs](https://octomind.run/docs/).

## Como contribuir

O que mais ajuda são **agentes e skills**. Um cardiologista poderia publicar a skill `doctor-medication-info`, um advogado tributarista `lawyer-us-law`, um pesquisador de segurança `security-code-review`. Basta um arquivo `SKILL.md`, e todo mundo com aquele problema ganha um agente que conhece a área.

- [Como escrever um agente de tap](https://github.com/muvon/octomind-tap)
- [Issues abertas](https://github.com/Muvon/octomind/issues/171)

Contribuições de código também são bem-vindas. Configure os hooks e rode a validação antes de dar push:

```bash
pip install pre-commit && pre-commit install
make dev    # checagem de formatação, check, Clippy em 4 conjuntos de features, testes de debug
```

Os commits seguem o [Conventional Commits](https://www.conventionalcommits.org). Guia completo, visão geral da arquitetura e convenções de código: [CONTRIBUTING.md](CONTRIBUTING.md) · detalhes internos: [Arquitetura](doc/dev/02-architecture.pt-br.md).

A participação na comunidade segue o nosso [Código de conduta](CODE_OF_CONDUCT.md). Relate vulnerabilidades em particular seguindo a [política de segurança](SECURITY.md).

## Licença

Apache License 2.0; veja [LICENSE](LICENSE).

---

<div align="center">
  <strong>Octomind</strong> por <a href="https://muvon.io">Muvon</a> · <a href="https://octomind.run">Site</a> · <a href="https://octomind.run/docs/">Documentação</a>
</div>
