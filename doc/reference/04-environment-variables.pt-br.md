# Referência de variáveis de ambiente

Use esta referência para configurar credenciais, mover o estado ou diagnosticar a inicialização e os scripts com
variáveis de ambiente. Ela lista as variáveis que o próprio Octomind lê (em `src/`), as que a biblioteca de modelos dele lê
e as que só builds e testes usam.

## Primeiros passos

```bash
octomind login
octomind run
```

Para uma chave de provedor que você mesmo gerencia, guarde o valor no ambiente ou no `.env` e selecione um modelo
correspondente. O `octomind config` mostra a presença/origem da credencial sem exibir a chave.

## Suporte a arquivos .env

O Octomind carrega arquivos `.env` automaticamente na inicialização, como alternativa a exportar variáveis no shell. Isso é
útil para chaves de api:

```bash
# .env
OPENROUTER_API_KEY="YOUR_PROVIDER_KEY"
```

Dois locais de `.env` são carregados, em ordem de precedência (o posterior tem precedência):

1. **Escopo do usuário** — `<config_dir>/.env` no diretório de configuração compartilhado (sob `OCTOMIND_DATA_DIR` ou a raiz de dados padrão, independente de `OCTOMIND_CONFIG_PATH`). Compartilhado entre todos os projetos.
2. **Local do projeto** — `./.env` no diretório de trabalho atual. Sobrescreve o arquivo de escopo do usuário.

As variáveis de ambiente do sistema são a base; os dois arquivos `.env` as sobrescrevem.

Comportamentos principais:

- **O `.env` sobrescreve o ambiente do sistema.** Quando uma variável está definida nos dois, o valor do `.env` tem precedência.
- **O `.env` do projeto sobrescreve o do usuário.** Uma chave definida no diretório de trabalho tem precedência sobre a mesma chave no diretório de configuração compartilhado.
- **Valores vazios são tratados como "não definidos".** Uma variável com valor vazio (ou só espaços) é informada como `NotFound` na detecção de origem de chave de api — mas ainda sobrescreve um valor anterior. Provedores individuais não precisam tratar strings vazias como ausentes.
- **Rastreio de origem.** As linhas de status de credencial no `octomind config` mostram se cada variável veio do ambiente do sistema (`System`) ou de um arquivo `.env` (`DotEnv`). O Octomind compara os valores antes e depois de carregar o `.env`, então
  um valor idêntico no `.env` ainda é informado com a origem de ambiente original.

`YOUR_PROVIDER_KEY` é a credencial que você obtém daquele provedor. A leitura do `.env` acontece antes da carga da CLI/configuração;
erros de leitura imprimem um aviso e interrompem as etapas restantes do dotenv. Defina `OCTOMIND_DATA_DIR` no ambiente de inicialização se
quiser que ele escolha o local do `.env` de escopo do usuário.

## Chaves de api

Por segurança, todas as chaves de api são lidas de variáveis de ambiente. **Nunca coloque chaves de api em arquivos de configuração** — o comando `octomind
config --api-key provider:key` é rejeitado de propósito em execução ("API keys can no longer be set in config
file for security reasons") e manda você exportar a variável de ambiente correspondente.

As variáveis de provedor são lidas pelo octolib, a biblioteca de modelos que o Octomind usa (versão 0.62.3, via
[providers.rs](../../src/providers.rs)). Os nomes abaixo são explícitos por provedor, não uma regra universal de prefixo em
maiúsculas. As chaves são lidas durante as verificações de credencial e as requisições do provedor. Sobrescritas de URL são
lidas quando as requisições são montadas, exceto as configurações do backend CLI, que são capturadas quando esse backend é
construído.

### Credenciais de provedor

Obrigatórias, salvo quando a linha diz o contrário; credenciais não definidas não são herdadas de outro provedor.

| Variável | Prefixo de modelo | Quando é lida / efeito |
|---|---|---|
| `OPENROUTER_API_KEY` | `openrouter` | Credencial do OpenRouter. |
| `OPENAI_API_KEY` | `openai` | Credencial da OpenAI; veja a ressalva de OAuth abaixo. |
| `ANTHROPIC_API_KEY` | `anthropic` | Credencial da Anthropic; veja a ressalva de OAuth abaixo. |
| `DEEPSEEK_API_KEY` | `deepseek` | Credencial do DeepSeek. |
| `GOOGLE_STUDIO_API_KEY` | `google-studio` | Credencial do Google AI Studio. |
| `GOOGLE_VERTEX_CREDENTIAL_FILE` | `google-vertex` | Caminho não vazio do JSON da conta de serviço, preferido à variável padrão do Google. |
| `GOOGLE_APPLICATION_CREDENTIALS` | `google-vertex` | Caminho reserva do JSON da conta de serviço. Também exibido pela inspeção de configuração do Octomind. |
| `AWS_BEARER_TOKEN_BEDROCK` | `amazon` | Bearer token não vazio do Bedrock; este adaptador não usa chaves de acesso SigV4. |
| `AWS_ACCESS_KEY_ID` | Só inspeção | Lida pelas linhas de status do `octomind config`; defini-la não autentica o adaptador atual do Bedrock. |
| `CLOUDFLARE_API_KEY` | `cloudflare` | Token do Workers AI. |
| `CLOUDFLARE_ACCOUNT_ID` | `cloudflare` | Identificador de conta obrigatório ao montar uma requisição. |
| `CEREBRAS_API_KEY` | `cerebras` | Credencial da Cerebras. |
| `GROQ_API_KEY` | `groq` | Credencial da Groq. |
| `TOGETHER_API_KEY` | `together` | Credencial da Together. |
| `FIREWORKS_API_KEY` | `fireworks` | Credencial da Fireworks. |
| `NVIDIA_API_KEY` | `nvidia` | Credencial da NVIDIA. |
| `MINIMAX_API_KEY` | `minimax` | Credencial da MiniMax. |
| `MOONSHOT_API_KEY` | `moonshot`, `kimi` | Credencial compartilhada pelo prefixo canônico e pelo alias. |
| `XAI_API_KEY` | `xai` | Credencial da xAI. |
| `ZAI_API_KEY` | `zai` | Credencial da Z.AI. |
| `BYTEPLUS_API_KEY` | `byteplus` | Credencial da BytePlus. |
| `ALIBABA_API_KEY` | `alibaba` | Credencial da Alibaba. |
| `FEATHERLESS_API_KEY` | `featherless` | Credencial da Featherless. |
| `HETZNER_API_KEY` | `hetzner` | Credencial da Hetzner. |
| `OPENCODE_API_KEY` | `opencode-zen`, `opencode-go` | Credencial compartilhada pelos dois adaptadores OpenCode. |
| `INCEPTION_API_KEY` | `inception` | Credencial da Inception Labs. |
| `META_API_KEY` | `meta` | Credencial da Meta Model API; cai para `MODEL_API_KEY` quando ausente. |
| `TINKER_API_KEY` | `tinker` | Credencial do Tinker. |
| `WEBWRIGHT_API_KEY` | `webwright` | Credencial do WebWright. |
| `ISOQUANT_API_KEY` | `isoquant` | Credencial da Isoquant. |
| `REFLECTION_API_KEY` | `reflection` | Credencial da Reflection. |
| `XIAOMI_API_KEY` | `xiaomi` | Credencial do Xiaomi MiMo. |
| `OCTOHUB_API_KEY` | `octohub` | Credencial do gateway; o `octomind login` a grava no `.env` compartilhado e no processo atual. A consulta de conta também a lê para migração legada. |
| `OLLAMA_API_KEY` | `ollama` | Opcional; omitida vira credencial vazia. |
| `LOCAL_API_KEY` | `local` | Opcional; omitida vira credencial vazia. |

```bash
export OPENROUTER_API_KEY="YOUR_PROVIDER_KEY"
echo "Explain this project" | octomind run --model openrouter:anthropic/claude-sonnet-4 --format plain
```

### Variáveis de OAuth

| Variável | Quando é lida / efeito |
|---|---|
| `OPENAI_OAUTH_ACCESS_TOKEN` | O caminho de requisição OAuth da OpenAI no octolib tem prioridade sobre a autenticação por chave. |
| `OPENAI_OAUTH_ACCOUNT_ID` | Obrigatória junto do token OAuth da OpenAI no caminho de requisição dele. |
| `ANTHROPIC_OAUTH_ACCESS_TOKEN` | O caminho de requisição OAuth da Anthropic no octolib tem prioridade sobre a autenticação por chave. |

Antes de uma sessão da CLI começar, o Octomind procura uma chave de api, e essa verificação falha quando qualquer uma das
variáveis de token de acesso OAuth está definida. Então uma configuração só com OAuth não consegue iniciar o `octomind run`,
mesmo que o provedor suporte OAuth. Para usar uma chave de api, remova o token conflitante do `.env` e do ambiente de
inicialização:

```bash
unset OPENAI_OAUTH_ACCESS_TOKEN ANTHROPIC_OAUTH_ACCESS_TOKEN
octomind config
```

### Roteamento de provedores e sobrescritas de endpoint

Cada variável de URL substitui a URL de requisição padrão do adaptador, salvo quando a linha diz “URL base”. Deixe-a sem definir para usar o
endpoint embutido. Não há `GOOGLE_API_URL` genérica nem fallback universal `<PREFIX>_API_URL`.

| Variável | Quando é lida / efeito |
|---|---|
| `GOOGLE_VERTEX_PROJECT_ID` | Valor não vazio sobrescreve o `project_id` do JSON da conta de serviço na URL padrão do Vertex. |
| `GOOGLE_VERTEX_LOCATION` | Região da URL padrão do Vertex; sem definir/vazia vira `us-central1`. |
| `AWS_BEDROCK_REGION` | Região da URL padrão do Bedrock; sem definir vira `us-east-1`. |
| `OPENROUTER_API_URL` | Endpoint de requisição do OpenRouter. |
| `OPENAI_API_URL` | Endpoint de requisição da OpenAI. |
| `ANTHROPIC_API_URL` | Endpoint de requisição da Anthropic. |
| `GOOGLE_VERTEX_API_URL` | Endpoint completo do Vertex; dispensa montar a URL com projeto/local. |
| `GOOGLE_STUDIO_API_URL` | Endpoint do Google AI Studio. |
| `AWS_BEDROCK_API_URL` | Endpoint do Bedrock, sobrescrevendo a URL regional. |
| `CLOUDFLARE_API_URL` | Sobrescrita completa do endpoint do Workers AI; a URL padrão é montada a partir de `CLOUDFLARE_ACCOUNT_ID`. |
| `CEREBRAS_API_URL` | Endpoint da Cerebras. |
| `GROQ_API_URL` | Endpoint da Groq. |
| `FIREWORKS_API_URL` | Endpoint da Fireworks. |
| `NVIDIA_API_URL` | Endpoint da NVIDIA. |
| `MINIMAX_API_URL` | Endpoint da MiniMax. |
| `ZAI_API_URL` | Endpoint da Z.AI. |
| `BYTEPLUS_API_URL` | Endpoint da BytePlus. |
| `ALIBABA_API_URL` | Endpoint da Alibaba. |
| `FEATHERLESS_API_URL` | Endpoint da Featherless. |
| `HETZNER_API_URL` | Endpoint da Hetzner. |
| `OPENCODE_ZEN_API_URL` | Endpoint do OpenCode Zen. |
| `OPENCODE_GO_API_URL` | Endpoint do OpenCode Go. |
| `XAI_API_URL` | Endpoint Responses da xAI. |
| `OCTOHUB_API_URL` | URL base do OctoHub. |
| `OLLAMA_API_URL` | Endpoint de chat do Ollama compatível com OpenAI. |
| `LOCAL_API_URL` | Endpoint de chat auto-hospedado compatível com OpenAI. |
| `INCEPTION_API_URL` | Endpoint de requisição da Inception Labs. |
| `META_API_URL` | Endpoint de requisição da Meta Model API. |
| `TINKER_API_URL` | Endpoint de requisição do Tinker. |
| `WEBWRIGHT_API_URL` | Endpoint de requisição do WebWright. |
| `DEEPSEEK_API_URL` | Endpoint do DeepSeek. |
| `MOONSHOT_API_URL` | Endpoint da Moonshot. |
| `TOGETHER_API_URL` | Endpoint da Together. |
| `ISOQUANT_API_URL` | Endpoint da Isoquant. |
| `REFLECTION_API_URL` | Endpoint da Reflection. |
| `XIAOMI_API_URL` | Endpoint do Xiaomi MiMo. |
| `ALIBABA_WORKSPACE_ID` | Workspace da Alibaba; sem `ALIBABA_API_URL`, e a menos que `ALIBABA_API_MODE=openai`, seleciona o endpoint Anthropic Messages do workspace. |
| `<PREFIX>_API_MODE` | `anthropic` ou `openai`, o protocolo a usar; outros valores são recusados. Lida para `alibaba`, `deepseek`, `isoquant`, `local`, `minimax`, `moonshot`, `tinker`, `xiaomi` e `zai`. |
| `LOCAL_ANTHROPIC_MODELS` | IDs de modelo `local:`, separados por vírgula, que sempre usam o protocolo Anthropic Messages. |

Para o seu serviço local em execução (troque o modelo por um que ele sirva):

```bash
export LOCAL_API_URL="http://127.0.0.1:8080/v1/chat/completions"
octomind run --model local:my-model
```

### Variáveis de backend do meta-provedor CLI

`cli:BACKEND/MODEL` roda um executável instalado. O Octomind não verifica credenciais para `cli`; o programa
externo cuida da própria autenticação. O nome normalizado do backend vai em maiúsculas nos nomes das variáveis.

| Variável | Comportamento padrão / sobrescrita na construção do backend |
|---|---|
| `CLI_<BACKEND>_COMMAND` | Executável; normalmente o nome do backend (`cursor` usa `cursor-agent`). |
| `CODEX_COMMAND` | Fallback legado do executável Codex depois de `CLI_CODEX_COMMAND`; padrão `codex`. |
| `CLI_<BACKEND>_EXTRA_ARGS` | Vazia; argumentos extras separados por espaço em branco, sem interpretar aspas do shell. |
| `CLI_<BACKEND>_MODEL_FLAG` | `-m`; flag genérica de argumento de modelo do backend. |
| `CLI_<BACKEND>_PROMPT_FLAG` | `-p`; flag genérica de argumento de prompt do backend. |
| `CLI_CODEX_REASONING_EFFORT`, `CODEX_REASONING_EFFORT` | A primeira variável tem precedência; `low`, `medium`, `high`; sem definir/inválida vira `high`. |
| `CLI_CODEX_SKIP_GIT_CHECK`, `CODEX_SKIP_GIT_CHECK` | Qualquer um dos valores verdadeiro faz pular a verificação; padrão false. Verdadeiros: `1`, `true`, `yes`, `on`, sem diferenciar maiúsculas. |

```bash
export CLI_CODEX_COMMAND="codex"
export CLI_CODEX_REASONING_EFFORT="high"
octomind run --model cli:codex/gpt-5
```

## Configuração do Octomind

| Variável | Descrição |
|----------|-------------|
| `OCTOMIND_DATA_DIR` | Sobrescreve o diretório que guarda o estado durável do Octomind — configuração, sessões, logs, cache. Os sockets de execução locais e os caches de modelo de dependências ficam à parte. Lida sempre que um caminho de dados é resolvido. Padrão: `~/.local/share/octomind` (Linux/macOS) ou `%LOCALAPPDATA%\octomind` (Windows). Redirecionar `HOME` não funciona no Windows, então esta é a forma portável de rodar o octomind contra um diretório de estado descartável. |
| `OCTOMIND_CONFIG_PATH` | Lida na inicialização para escolher o caminho principal de carga/migração/gravação da configuração. O valor é o caminho do TOML principal; o diretório pai vira o diretório de configuração do merge de vários arquivos (todos os `*.toml` de lá são mesclados). Arquivo padrão: `~/.local/share/octomind/config/config.toml` (Linux/macOS) ou `%LOCALAPPDATA%\octomind\config\config.toml` (Windows). |
| `OCTOMIND_SKILLS` | **Nomes exatos de skills**, separados por vírgula, a pré-carregar no início da sessão. Sem aliases, globs nem busca semântica; nomes desconhecidos falham individualmente. Já uma etapa de workflow ou um bind de WebSocket que nomeia uma skill falha com `Skill <name> not found`. |
| `OCTOMIND_CAPABILITIES` | **Nomes exatos de capacidades instaladas**, separados por vírgula, a forçar ativação no início da sessão. Sem aliases de provedor/ferramenta nem correspondência aproximada; os filtros de domínio e de ambiente obrigatório continuam valendo. |
| `OCTOMIND_RUN_LEDGER` | Definida por `octomind workflow` para suas etapas: caminho do registro privado de custos da execução. Os processos filhos a herdam e acrescentam o custo de cada resposta do modelo. Você não a define. |
| `OCTOMIND_RUN_STEP` | Definida junto com `OCTOMIND_RUN_LEDGER`: para qual etapa do workflow um processo trabalha, para que a execução informe o custo por etapa. |
| `OCTOMIND_SERVER_TOKEN` | Segredo compartilhado que todo handshake WebSocket precisa apresentar como `Authorization: Bearer <token>`. Só por ambiente, para nunca aparecer no `ps`; sem definir, desativa a autenticação. Veja [Servidor WebSocket](../integration/01-websocket-server.pt-br.md). |
| `OCTOMIND_API_URL` | Lida ao fazer chamadas de conta/login de dispositivo ou telemetria; padrão `https://api.octomind.run`. Sobrescreve a URL base do plano de controle, não o roteamento de modelos. |
| `OCTOMIND_PANEL_URL` | Lida ao montar links de login; substitui o prefixo antes de `/app` pela URL do painel configurada. Sem definir, ou em URLs sem `/app`, nada muda. |
| `OCTOMIND_MEDIA_ROOT` | Lida a cada resolução de anexo; diretório em que o servidor WebSocket procura exatamente um arquivo de anexo cujo nome começa com `<id>.`. Padrão: `/home/octo/.octomind/media`. Veja [Servidor WebSocket](../integration/01-websocket-server.pt-br.md). |
| `OCTOMIND_SHARE_URL` | Lida ao compartilhar/analisar; URL base do visualizador web usada por `/share` (endpoint de envio) e `/analyze` (link do visualizador). O padrão é `https://octomind.run`. Sobrescreva só para apontar a uma instância auto-hospedada ou um servidor local de desenvolvimento. |
| `OCTOMIND_TELEMETRY` | Lida na inicialização da telemetria. Defina `0`/`false`/`off`/`no` para desativar a telemetria de uso nesta execução, `log` para imprimir o payload no stderr em vez de enviá-lo, ou qualquer outro valor para forçá-la ligada seja qual for a configuração. Sem definir = segue `telemetry` na configuração (ligada por padrão). Veja [Telemetria](#telemetria). |
| `DO_NOT_TRACK` | O padrão de opt-out entre ferramentas ([consoledonottrack.com](https://consoledonottrack.com)). Lida na inicialização da telemetria. Qualquer valor aparado diferente de vazio/`0`/`false` (sem diferenciar maiúsculas em `false`) desativa a telemetria, e é respeitada **antes** de `OCTOMIND_TELEMETRY` e da configuração. |
| `RUST_LOG` | Filtro de tracing (sintaxe padrão de `tracing`/`env_logger`, por exemplo `RUST_LOG=debug` ou `RUST_LOG=octomind=debug`). Na inicialização de logs no modo CLI (inclusive `run --daemon`), defini-la liga o subscriber de tracing no stderr (sem definir = só as macros de log coloridas, sem tracing). Nos modos ACP/WebSocket, sobrescreve o filtro derivado de `log_level` no arquivo de log de debug de cada modo. |

```bash
OCTOMIND_DATA_DIR=/tmp/octomind-demo octomind config
OCTOMIND_CONFIG_PATH=./octomind-config/config.toml octomind config --validate
RUST_LOG=octomind=debug octomind run
OCTOMIND_API_URL=http://127.0.0.1:8000 OCTOMIND_PANEL_URL=http://127.0.0.1:5173 octomind login --no-browser
OCTOMIND_MEDIA_ROOT=/srv/octomind/media octomind server
OCTOMIND_SHARE_URL=http://127.0.0.1:5173 octomind run
```

Para pré-carregar, escolha nomes instalados pelo `/skill` da sessão e pela descoberta de capacidades. Por exemplo, se
`code-review` e `filesystem` estiverem instalados e elegíveis:

```bash
OCTOMIND_SKILLS=code-review OCTOMIND_CAPABILITIES=filesystem octomind run developer
```

## Telemetria

O Octomind envia relatórios de uso para que possamos decidir o que melhorar na CLI. Os relatórios são anônimos, a menos que
você esteja logado no Octomind hub; nesse caso, ficam vinculados à sua conta. A telemetria vem **ligada por padrão**. Desligue com
`DO_NOT_TRACK=1`, `OCTOMIND_TELEMETRY=0` ou `telemetry = false` na configuração.
Desativar a telemetria é local e imediato: nenhuma requisição é feita para anunciar isso, e nada é guardado em buffer.

A primeira execução cujo stderr seja um terminal imprime uma vez um aviso de três linhas: o que é enviado, como desligar e como
ver o payload. Um arquivo chamado `telemetry-notice` no diretório de configuração registra que ele foi mostrado.

Para ver exatamente o que seria enviado, rode qualquer comando com `OCTOMIND_TELEMETRY=log`. O payload JSON é impresso no
stderr na saída e nenhuma requisição é feita. `DO_NOT_TRACK=1` ainda tem precedência: com ela definida, nada é registrado nem impresso.

**O que é enviado** — uma linha `start` por invocação, uma linha `session` quando uma sessão ou workflow termina, e uma linha `error`
quando um comando falha ou o programa sofre um panic:

- nome do subcomando e os **nomes** longos das flags usadas (nunca os valores)
- versão da CLI, SO, arquitetura, origem da instalação (brew/cargo/docker/source/binary), variante da release
  (`full`, `tui`, `server`, `headless`), se roda dentro do WSL e quantos plugins a configuração liga
- se a execução é interativa, em CI, com login ou a primeira
- formato da sessão: tag do agente, id de provedor e modelo, duração, turnos, contagem de chamadas
  de ferramenta, contagens de tokens (entrada, saída, leitura de cache, escrita de cache, raciocínio, economizados por compressão), custo, número de
  compressões, número de servidores MCP, flags de retomada/sandbox/somente leitura e quantas vezes você a interrompeu com Ctrl+C
- como a sessão terminou: `ok`, `stopped` quando um limite de gasto a encerrou, ou `error` com um tipo fixo (os
  tipos de provedor abaixo, ou `io`, `parse`, `other`). Só uma execução por pipe e um workflow são registrados como `error`: uma
  sessão interativa, ACP ou WebSocket sobrevive a um turno que falha, contado nas falhas de provedor
- tempo gasto esperando o modelo, rodando ferramentas, e o número e o tempo total dos turnos que você iniciou
- quantas execuções de subagentes a sessão iniciou
- **contagens** destes eventos dentro de uma sessão, sob nomes fixos: um subagente atendido neste processo ou iniciado como
  processo, um servidor MCP que falhou ao iniciar, uma chamada de ferramenta recusada por guardrail, um hook ou validator de guardrail cuja
  saída chegou ao modelo, um script de validação de skill que falhou, uma skill ou capacidade ativada, um turno encerrado pelo
  limite de rodadas idênticas e uma resposta vazia do modelo que foi pedida de novo
- **contagens** de chamadas por ferramenta, de falhas por ferramenta e de cada comando com barra.
  Nomes de ferramentas embutidas vão como são; toda outra ferramenta (MCP)
  é reduzida a uma categoria fixa como `ext:github`, porque os nomes de ferramentas MCP
  vêm da sua configuração
- **contagens** de falhas de provedor por tipo fixo (`rate_limit`, `overloaded`, `auth`,
  `context_length`, `server`, `timeout`, `network`) — só contagens, nunca a
  mensagem do provedor
- em `octomind workflow`: o `name` declarado do workflow (o rótulo dentro do
  arquivo, nunca o caminho de onde foi carregado), número de etapas, totais e se falhou
- em um panic: o lugar no código-fonte do próprio Octomind onde ele foi lançado, como arquivo e linha, tal como
  `src/acp/hosted.rs:332` (numa dependência, `tokio-1.54.1/src/runtime/park.rs:7`), com o subcomando e o
  tempo desde o início. A mensagem do panic não é enviada
- um id de instalação aleatório local, gerado na sua máquina, sem vínculo com identidade alguma. Se
  você estiver logado, o evento é atribuído à sua conta.

**O que nunca é enviado** — seu código, prompts, respostas do modelo, caminhos de arquivo, argumentos de ferramenta, comandos de shell, valores de
ambiente, nomes ou remotes de repositórios e mensagens de erro. Falhas são informadas só como um slug fixo (`network`,
`timeout`, `io`, `parse`, `panic`, `other`); um panic acrescenta o local no código descrito acima.

As chaves exatas transmitidas são:

| Objeto | Chaves |
|---|---|
| Lote | `v`, `machine_id`, `version`, `os`, `arch`, `install`, `events` |
| Identidade do evento | `name`, `ts`, `command`, `flags`, `kind`, `agent`, `provider`, `model`, `outcome`, `error_kind`, `location` |
| Medidas do evento | `duration_ms`, `turns`, `tool_calls`, `tokens_in`, `tokens_out`, `tokens_cached`, `tokens_reasoning`, `cost_micro`, `compressions`, `mcp_servers`, `api_ms`, `tool_ms`, `user_turns`, `turn_ms`, `tokens_cache_write`, `tokens_saved`, `agent_runs`, `plugins`, `cancels` |
| Contagens do evento | `tools`, `tool_errors`, `commands`, `api_errors`, `counts` |
| Estado do evento | `build`, `wsl`, `readonly`, `resumed`, `sandbox`, `tty`, `ci`, `signed_in`, `first_run` |

As chaves de `counts` são `agent_hosted`, `agent_process`, `mcp_start_failed`, `guardrail_block`, `hook_note`,
`validator_note`, `skill_validation_failed`, `skill`, `capability`, `stop_identical_rounds` e `empty_retry`.

Campos opcionais vazios/padrão são omitidos; o custo é um inteiro em micro-USD.

Tudo que é transmitido é um campo nomeado de uma struct em `src/telemetry.rs`; os identificadores declarados de agente/modelo/workflow
são strings. A contabilidade local não faz parte desse esquema de transmissão. Os eventos ficam
em buffer na memória e são enviados uma vez na saída com um timeout de 2 segundos — o envio pode somar até esse tempo à saída, e
falhas só são registradas em debug.

Um panic encerra o programa antes que algo seja enviado, então a linha dele é gravada em `telemetry-crashes.jsonl` no diretório
de dados e enviada pela próxima execução. No máximo as 10 mais novas esperam ali. Uma execução com a telemetria desligada não envia nada
e apaga o arquivo.

`complete` e `compact` pulam a inicialização da telemetria. As contagens de ferramentas, comandos e eventos são mantidas por sessão, então um
processo que atende várias sessões (o servidor WebSocket, um agente ACP, um agente hospedado no processo de outra sessão,
uma execução interativa depois de `/new`) informa as contagens de cada sessão e o tempo desde que carregou aquela sessão. O
servidor WebSocket registra uma linha de sessão quando um cliente fecha a sessão ou a encerra com um comando, e a envia na
hora. Em Ctrl+C ou SIGTERM, ele registra uma linha para cada sessão que ainda mantém, fecha os servidores MCP e envia o que está
em buffer antes de sair com status 0; um segundo Ctrl+C ou SIGTERM o encerra na hora com status 130. Uma sessão no
meio de um turno nesse momento não é informada, nem o que o servidor contou fora de qualquer sessão, como
um servidor MCP que falhou quando o servidor iniciou. As linhas start também
leem `CI` (verdadeira pela mesma regra de `DO_NOT_TRACK`) e `GITHUB_ACTIONS` (qualquer valor Unicode presente, inclusive vazio);
elas definem o campo `ci` e não mudam a operação da sessão.

```bash
DO_NOT_TRACK=1 octomind run
OCTOMIND_TELEMETRY=0 octomind run
OCTOMIND_TELEMETRY=log octomind run   # print the payload, send nothing
```

## Script de instalação

Variáveis usadas pelo `install.sh` em ambientes automatizados/CI.

| Variável | Descrição |
|----------|-------------|
| `GITHUB_TOKEN` | Token da API do GitHub para requisições de instalação autenticadas |
| `GH_TOKEN` | Variável de token alternativa (convenção da CLI do GitHub) |
| `OCTOMIND_INSTALL_DIR` | Sobrescreve o diretório de instalação (padrão: `~/.local/bin/`) |
| `OCTOMIND_VERSION` | Instala uma versão específica em vez da mais nova |

```bash
OCTOMIND_INSTALL_DIR="$HOME/.local/bin" bash install.sh
```

Rode a partir de um checkout do código; `GITHUB_TOKEN`, `GH_TOKEN` e `OCTOMIND_VERSION` são valores fornecidos pelo usuário quando preciso.
São entradas do instalador, não leituras no runtime Rust.

## Específicas do OpenRouter

Estes cabeçalhos de atribuição controlam como o OpenRouter identifica e classifica o app.

| Variável | Padrão | Descrição |
|----------|---------|-------------|
| `OPENROUTER_APP_TITLE` | `"Octomind"` | Título do aplicativo enviado ao OpenRouter |
| `OPENROUTER_HTTP_REFERER` | `"https://octomind.run"` | Referer HTTP enviado ao OpenRouter |
| `OPENROUTER_APP_CATEGORIES` | `"cli-agent"` | Categorias de app do OpenRouter separadas por vírgula (`X-OpenRouter-Categories`) |

Normalmente você não as define: o Octomind as define automaticamente com os padrões listados na inicialização (na etapa de carga
do `.env`, que roda sempre, mesmo sem arquivo `.env`) **só se ainda não estiverem definidas**.
Exporte seu próprio valor para sobrescrever o padrão.

```bash
OPENROUTER_APP_TITLE="My Octomind setup" OPENROUTER_HTTP_REFERER="https://example.org" octomind run
```

## Variáveis de template

Os marcadores de prompt de papel e o `octomind vars` estão documentados na [Referência de
configuração](03-config-reference.pt-br.md#variáveis-de-template); não são variáveis de ambiente do processo.

## Variáveis de ambiente de hooks de webhook

Disponíveis para os scripts de hook ao processar webhooks recebidos.

| Variável | Descrição |
|----------|-------------|
| `HOOK_NAME` | Nome do hook que disparou |
| `HOOK_METHOD` | Método HTTP, sempre `POST` porque outros métodos são rejeitados antes de o script rodar |
| `HOOK_PATH` | Caminho da requisição |
| `HOOK_QUERY` | Query string |
| `HOOK_CONTENT_TYPE` | Valor do cabeçalho Content-Type |
| `HOOK_SESSION` | Nome da sessão à qual o hook está ligado |
| `HOOK_HEADER_*` | Cada cabeçalho HTTP como `HOOK_HEADER_<NAME>` (em maiúsculas, hifens viram sublinhados) |

Num script de processamento de webhook, o corpo bruto vai no stdin. Este corpo executável imprime uma mensagem a injetar:

```bash
#!/bin/sh
printf 'Webhook %s received at %s\n' "$HOOK_NAME" "$HOOK_PATH"
cat
```

Configure o caminho com `[[hooks]].script`; veja a configuração que roda na [Referência de configuração](03-config-reference.pt-br.md#hooks).

## Variáveis de scripts de ferramenta local e guardrail

São contratos de processo filho definidos pelo Octomind, não configuração de inicialização:

| Variável | Uso no script |
|----------|----------------|
| `OCTOMIND_TOOL_NAME` | Nome de ferramenta local do projeto |
| `OCTOMIND_PARAM_<NAME>` | Um parâmetro de ferramenta local, com o nome em maiúsculas; valores complexos são strings JSON |
| `OCTOMIND_WORKDIR` | Ferramentas locais, pipes, hooks, validators e monitores; workdir da sessão atual |
| `OCTOMIND_SCRIPT_DIR` | Pipes, hooks e validators de guardrail; diretório do script original, já que `$0` é a cópia instantânea da sessão |
| `OCTOMIND_ROLE` | Pipes e validators de guardrail; papel atual |
| `PIPE_NAME`, `PIPE_RUN_COUNT`, `SESSION_MESSAGE_COUNT` | Identidade e contadores por sessão do `[[pipe]]` de guardrail |
| `OCTOMIND_CAPABILITY`, `OCTOMIND_TOOL`, `OCTOMIND_SUCCESS` | Metadados de chamada do `[[hook]]` de guardrail; sucesso é `1` ou `0` |
| `OCTOMIND_VALIDATOR` | Nome do `[[validator]]` de guardrail |
| `OCTOMIND_MONITOR_ID` | Identificador do comando monitor embutido |

Use os metadados exportados dentro do script correspondente, por exemplo numa ferramenta local:

```bash
#!/bin/sh
printf 'Tool %s in %s\n' "$OCTOMIND_TOOL_NAME" "$OCTOMIND_WORKDIR"
```

Os filhos MCP stdio herdam o ambiente do processo; entradas `env` explícitas do servidor sobrescrevem os valores herdados. Veja [Ferramentas
MCP](../usage/07-mcp-tools.pt-br.md).

## Nomes de ambiente dinâmicos

| Configuração | Quando é lido / comportamento de sobrescrita |
|---|---|
| Marcadores `{{ENV:KEY}}` de tap | Na resolução do agente, lê a variável nomeada; valores não definidos podem ser pedidos de forma interativa, acrescentados ao `./.env` do diretório de inicialização e guardados no processo; um valor explicitamente vazio é aceito. |
| `command`, `args`, `env` de stdio MCP ou `headers` HTTP com `{{ENV:KEY}}` | Resolvidos a partir do ambiente pai antes de iniciar/conectar. Dependências ausentes/vazias bloqueiam a ativação da capacidade. Entradas explícitas do filho sobrescrevem valores herdados. |
| Predicados de regra de skill `env(KEY)` / `env(KEY=value)` | Na correspondência de regras, comparam a variável nomeada com o valor exato indicado, ou exigem presença não vazia quando não há valor. |
| Inspeção de origem de credencial | O `octomind config` registra todas as variáveis de ambiente Unicode antes de carregar o `.env` e lê as chaves de que precisa para o status; não define outras configurações. |

```toml
[[mcp.servers]]
name = "private-api"
type = "http"
url = "http://127.0.0.1:9000/mcp"
headers = { Authorization = "Bearer {{ENV:PRIVATE_API_TOKEN}}" }
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

Defina `PRIVATE_API_TOKEN` com a credencial do seu servidor antes de conectar; o nome da chave é escolhido por esta configuração.

## Variáveis de runtime e plataforma

| Variável | Efeito |
|----------|--------|
| `XDG_RUNTIME_DIR` | No Unix, coloca os sockets/arquivos PID de sessão em `$XDG_RUNTIME_DIR/octomind`; senão o Octomind usa um diretório temporário do sistema por usuário. |
| `KITTY_WINDOW_ID` | Sinaliza suporte ao protocolo gráfico do Kitty para exibir imagens no terminal. |
| `TERM` | Um valor contendo `kitty` também escolhe o protocolo de imagens do Kitty. |
| `TERM_PROGRAM` | `ghostty`/`WezTerm` escolhem os gráficos do Kitty; `iTerm.app`/`Tabby`/`vscode` escolhem o protocolo de imagens do iTerm2. |
| `SHELL` | Lida para as informações de sistema do prompt; sem definir, mostra `unknown`. Não escolhe o runner de dependências do tap. |
| `ProgramFiles`, `ProgramFiles(x86)` | Na inicialização dos scripts de dependência no Windows, procura `Git/bin/bash.exe` nesses diretórios antes de cair para o `bash` do PATH. |
| `HOME`, `LOCALAPPDATA` | Entradas de plataforma da biblioteca de diretórios para os caminhos padrão de dados/home; `HOME` também é salva/restaurada diretamente em testes de skill. |
| `TMPDIR` | Entrada de diretório temporário da plataforma no macOS/Unix; afeta arquivos de runtime e snapshots de extração via `std::env::temp_dir()`. |
| `PATH` | Busca de executáveis por subprocessos/dependências; salva/restaurada diretamente por testes do código e lida pelo provedor CLI. |
| `CODEX_API_KEY`, `OPENAI_API_KEY`, `GEMINI_API_KEY` | Chaves de api dos engines `codex` e `antigravity`; sem uma delas, o engine usa o próprio login. Veja [Engines externos](../integration/06-outside-engines.md). |
| `WSL_DISTRO_NAME` | A presença dela marca uma linha de telemetria como vinda do WSL. |

Essas entradas são lidas ao resolver um diretório, executável, prompt ou protocolo de imagem, não como sobrescritas de TOML.
A presença de `KITTY_WINDOW_ID` tem precedência sobre `TERM`, que tem precedência sobre `TERM_PROGRAM`. O Octomind não lê `HF_HUB_CACHE` nem
`HF_HOME` em `src/`; o carregador de Hugging Face do octolib travado define `HF_HOME` para o cache de modelos compartilhado. Não conte
com esses nomes antes documentados para mover os pesos de embedding do Octomind. Os downloads de modelos são separados do cache
de vetores em `OCTOMIND_DATA_DIR/cache/embeddings`.

```bash
XDG_RUNTIME_DIR=/tmp octomind run --name runtime-demo
```

No Unix, isso usa `/tmp/octomind` com verificações de posse/permissão de diretório privado.

## Variáveis só de build e teste

Estão em `src/`, mas não são configurações da CLI em produção. Defini-las não roda benchmark nem teste.

| Variável | Quando é lida / padrão / finalidade |
|---|---|
| `CARGO_PKG_VERSION` | `env!` em tempo de compilação; embutida na versão da CLI, na marca, nas informações de implementação ACP/MCP, nas informações de cliente da conta e na telemetria. O Cargo a fornece. |
| `CARGO_MANIFEST_DIR` | `env!` em tempo de compilação nos testes; localiza fixtures do repositório. |
| `OCTOMIND_ACP_TEST_FIXTURE` | Marcador não vazio escolhe o fixture ACP de processo filho; normalmente ausente. |
| `OCTOMIND_RESOLVER_PROBE` | Marcador temporário de teste do resolver; salvo/restaurado para verificar o isolamento de dependências. |
| `GIT_DIR`, `GIT_WORK_TREE` | Salvas/restauradas nos testes de plugins para isolar verificações do Git; não sobrescrevem a configuração do Octomind. |

Os guardas de ambiente de teste também leem/salvam/restauram nomes arbitrários escolhidos pelos testes, inclusive as variáveis de runtime/provedor
acima. Esses nomes e valores de fixture não acrescentam opções de configuração em produção.

## Perguntas comuns

- **Por que uma chave exportada não prevaleceu?** Os dois arquivos `.env` sobrescrevem exports. Confira o arquivo do projeto por último; até uma
  atribuição vazia mascara o valor anterior.
- **Por que um caminho de configuração personalizado não carrega o `.env` dele?** A carga do dotenv do usuário sempre usa o diretório
  de configuração compartilhado padrão sob a raiz de dados. `OCTOMIND_CONFIG_PATH` só escolhe o comportamento de carga/gravação do TOML.
- **Por que o Bedrock diz que falta uma chave apesar de a configuração mostrar o AWS definido?** A linha de status verifica
  `AWS_ACCESS_KEY_ID`; o provedor exige `AWS_BEARER_TOKEN_BEDROCK`.
- **Por que o OAuth falha antes da primeira requisição?** O Octomind precisa de uma chave de api antes de uma sessão começar; veja a ressalva de OAuth.
- **Por que desativar a telemetria ainda deixa arquivos locais?** O opt-out da telemetria não desativa logs de sessão,
  contabilidade local nem arquivamentos de compressão.

## Mapa do código

Leituras diretas: [env_source.rs](../../src/config/env_source.rs), [loading.rs](../../src/config/loading.rs),
[directories.rs](../../src/directories.rs), [account.rs](../../src/account.rs), [telemetry.rs](../../src/telemetry.rs),
[client.rs](../../src/mcp/client.rs), [skill_auto.rs](../../src/mcp/runtime/skill_auto.rs) (`OCTOMIND_SKILLS`),
[skill.rs](../../src/mcp/runtime/skill.rs) (predicados `env(KEY)` de skill),
[capability.rs](../../src/mcp/runtime/capability.rs). Delegação/verificação prévia de provedores:
[providers.rs](../../src/providers.rs), [setup.rs](../../src/session/chat/session/setup.rs). Os nomes e
variáveis de provedor foram conferidos no código travado do `octolib 0.62.3`, `src/llm/factory.rs` e `src/llm/providers/*.rs`
(incluindo `cli/mod.rs`). O comportamento do cache de modelos está
em `src/embedding/provider/huggingface/mod.rs` e `src/storage.rs`.

## Veja também

- [Referência da CLI](01-cli-reference.pt-br.md)
- [Comandos de sessão](02-session-commands.pt-br.md)
- [Referência de configuração](03-config-reference.pt-br.md)
- [Guia de provedores](../usage/04-providers.pt-br.md)
