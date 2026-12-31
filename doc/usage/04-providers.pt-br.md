# Provedores de IA: roteamento multi-LLM e modelos locais

Escolha e autentique modelos usando `provider:model`. Este guia aborda o hub do Octomind, provedores diretos, endpoints
locais e modelos via CLI.

## Comece com o OctoHub

A configuração distribuída usa o hub do Octomind (modelos `octohub:`) por padrão. O jeito mais curto de configurar é rodar
`octomind` num terminal e escolher o hub na tela de primeira execução, ou fazer login direto:

```bash
octomind login
octomind
```

O `octomind login` inicia um fluxo de autorização de dispositivo, mostra um código curto e abre uma página de aprovação no navegador. Depois
da aprovação, o Octomind guarda `OCTOHUB_API_KEY` em `<data-dir>/config/.env` e a sessão da conta em
`<data-dir>/config/auth.json`. Você não precisa de credenciais separadas para os modelos que usa pelo hub.

O modelo padrão é `octohub:auto`. Para usar outro modelo que o hub oferece numa sessão, passe uma sobrescrita
explícita:

```bash
octomind run -m 'octohub:<model>'
```

Troque `<model>` por um nome de modelo que o hub oferece. O Octomind envia qualquer nome não vazio, e o hub decide se a sua
chave pode usar esse modelo.

Para usar outra implantação do gateway OctoHub, defina `OCTOHUB_API_URL` com a URL base e `OCTOHUB_API_KEY` com a
credencial emitida por ela. Por exemplo, se o seu gateway escuta localmente na porta 8080:

```bash
export OCTOHUB_API_URL="http://localhost:8080"
export OCTOHUB_API_KEY="your_key"
octomind run -m octohub:auto
```

### Roteamento por finalidade com `octohub:auto`

O Octomind diz para que serve cada requisição no cabeçalho `X-Model-Purpose`, para que um gateway possa escolher um modelo
para `octohub:auto` por finalidade. Ele envia um destes dois valores:

| Finalidade | Perfil do Octomind |
|---------|------------------|
| `main` | `[model]` |
| `compression` | `[compression.model]` |

A configuração distribuída usa `octohub:auto` nas duas. Isto são edições em perfis existentes, não uma substituição completa
da configuração; preserve os outros campos:

```toml
[model]
name = "octohub:auto"

[compression.model]
name = "octohub:auto"
```

O cabeçalho também reserva o valor `supervisor`, que o Octomind não envia mais: agora o plugin Besydr faz esse trabalho,
com as próprias requisições e configurações. O gateway controla o roteamento e a disponibilidade de modelos; o Octomind não
implementa a política de roteamento dele.

## Use suas próprias chaves

Você pode pular o hub. O caminho mais curto é a configuração interativa:

```bash
octomind configure
```

Escolha seu provedor, informe a chave quando pedida (entrada oculta) e escolha o modelo principal. A configuração então pergunta se a
compressão deve usar o mesmo modelo; responda `n` para escolher um mais barato para ela. A chave é salva no
`<data-dir>/config/.env` do escopo do usuário (permissões só para o dono no Unix), nunca no `config.toml`. A mesma tela
aparece no primeiro início interativo do `octomind` quando ainda não há configuração.

O Besydr, o programa que confere o trabalho do agente, usa dois modelos próprios, `octohub:auto` por padrão, que
precisam do hub. Por isso, quando o Besydr está instalado, a configuração pergunta `Set up Besydr's models now? [y/N]`
depois que você escolhe o provedor; `y` abre `besydr configure`.

Para configurar à mão, exporte a credencial. Por exemplo, para a OpenAI:

```bash
export OPENAI_API_KEY="your_key"
```

Troque `your_key` pela sua credencial. Na configuração gerada, mude `name` nos dois perfis existentes mantendo
as outras configurações. Sobrescrever só o modelo principal deixa o perfil de compressão distribuído no hub do Octomind:

```toml
[model]
name = "openai:gpt-5.6-sol"

[compression.model]
name = "openai:gpt-5.6-sol"
```

Depois valide e inicie uma sessão:

```bash
octomind config --validate
octomind run -m openai:gpt-5.6-sol
```

Use um modelo que sua conta no provedor possa acessar. Um modelo explícito de papel pode sobrescrever o padrão principal; veja
[Papéis](06-roles.pt-br.md) se aparecer um modelo diferente.

### Precedência dos arquivos de ambiente

Os clientes de provedor leem credenciais do ambiente. `octomind config --api-key` se recusa a salvar uma chave; coloque as
credenciais no ambiente ou num arquivo `.env`, ou deixe o `octomind configure` gravar o `.env` do usuário.

O Octomind carrega credenciais de três fontes, em que as posteriores sobrescrevem as anteriores:

1. Ambiente do processo
2. `<data-dir>/config/.env` do escopo do usuário
3. `./.env` local do projeto

Um `.env` de projeto pode escolher credenciais diferentes das do arquivo do usuário. Por exemplo, coloque esta linha em `.env`, usando sua
chave real, e mantenha o arquivo fora do controle de versão:

```bash
OPENAI_API_KEY="your_key"
```

Remova atribuições antigas de arquivos posteriores se quiser que um valor exportado valha. O tratamento de valor vazio varia por
provedor; não use uma atribuição em branco como fallback de credencial. `OCTOMIND_CONFIG_PATH` não muda o diretório de credenciais
do usuário.

## URLs de endpoints locais

No `octomind configure`, escolha `local` para qualquer servidor de modelos neste computador. A linha `ollama` é o Ollama Cloud.

`local:` usa por padrão `http://localhost:11434/v1/chat/completions`. `ollama:` usa por padrão
`https://ollama.com/v1/chat/completions`, então defina um endpoint explícito para usar um servidor Ollama local:

```bash
export OLLAMA_API_URL="http://localhost:11434/v1/chat/completions"
octomind run -m ollama:glm-5.3
```

Isso exige que o modelo esteja disponível no seu servidor em execução. Configure também a compressão se todas as requisições
de modelo devem ficar locais; um plugin como o Besydr tem as próprias configurações de modelo. Use o caminho completo do endpoint em `LOCAL_API_URL` e `OLLAMA_API_URL`; `OCTOHUB_API_URL` recebe
uma URL base. O adaptador `openai:` usa a Responses API; use `local:` para um endpoint local compatível com Chat Completions.

## Modelos locais apoiados em CLI

O meta-provedor especial `cli` executa uma CLI de agente local e pula a validação de credencial do provedor. O formato é
`cli:<backend>/<model>`:

```toml
[model]
name = "cli:codex/gpt-5.6-sol"
```

Escolha um modelo aceito pelo backend instalado e edite a tabela `[model]` existente. O backend
precisa estar instalado e autenticado à parte. Os adaptadores conhecidos são `codex`, `claude`, `cursor` e `gemini`; outros
nomes de backend usam o adaptador genérico. O executável é o nome do backend por padrão, exceto o Cursor, que usa
`cursor-agent`.

| Padrão de variável | Efeito |
|------------------|--------|
| `CLI_<BACKEND>_COMMAND` | Nome ou caminho do executável; o nome do backend vai em maiúsculas na variável |
| `CLI_<BACKEND>_EXTRA_ARGS` | Argumentos extras separados por espaço em branco, sem interpretar aspas do shell |
| `CLI_<BACKEND>_MODEL_FLAG` | Sobrescreve a flag de modelo do adaptador |
| `CLI_<BACKEND>_PROMPT_FLAG` | Sobrescreve a flag de prompt do adaptador |

O backend Codex também aceita estas variáveis de compatibilidade:

```bash
export CODEX_COMMAND="codex"
export CODEX_REASONING_EFFORT="medium"  # low | medium | high
export CODEX_SKIP_GIT_CHECK="false"
octomind run -m cli:codex/gpt-5.6-sol
```

`CLI_CODEX_COMMAND` e `CLI_CODEX_REASONING_EFFORT` têm precedência sobre os aliases `CODEX_`. A compressão ainda precisa
de um provedor próprio funcionando.

## Trocar de modelo

Sobrescreva só a invocação atual:

```bash
octomind run -m 'anthropic:claude-sonnet-4-6'
```

Mude a sessão ativa:

```text
/model openai:gpt-5.6-sol
/model anthropic:claude-sonnet-4-6
/model octohub:auto
```

Ou edite `[model].name` para o padrão persistente. Perfis de papel e de compressão podem sobrescrever o perfil principal,
como descrito em [Configuração](03-configuration.pt-br.md#perfis-de-modelo-e-finalidades).

## Diagnosticar a configuração de provedor

Inspecione as configurações carregadas e faça uma pequena requisição ao provedor:

```bash
octomind config --show
printf '%s\n' 'Reply with OK.' | octomind run --format plain
```

`config --show` informa o login do Octomind separado de uma chave de gateway exportada à mão. As linhas de credencial são
incompletas e incluem nomes legados de variáveis do Google/AWS; use a referência de provedores abaixo para as entradas corretas. A validação
de configuração verifica a configuração e os nomes de modelo, não a autenticação remota nem o acesso da conta.

Falhas comuns:

- `Invalid model format`: inclua as duas partes de `provider:model`.
- `Unsupported provider`: use um prefixo da referência de provedores abaixo.
- Credenciais ausentes: defina as variáveis do prefixo escolhido, ou rode `octomind login` para o hub padrão do Octomind.
- O hub do Octomind rejeita sua chave: force um login novo para substituir a credencial guardada na máquina:

```bash
octomind login --force
```

## Referência de provedores

A tabela reflete o `octolib` 0.62.3, travado no `Cargo.lock`. As variáveis de endpoint são sobrescritas opcionais.

| Provedor | Prefixo | Variáveis de credencial e roteamento | Sobrescrita de endpoint |
|----------|--------|----------------------------------|-------------------|
| ChatGPT | `chatgpt` | Faça login com `octomind login chatgpt`; usa seu plano ChatGPT | — |
| OpenRouter | `openrouter` | `OPENROUTER_API_KEY` | `OPENROUTER_API_URL` |
| OpenAI | `openai` | `OPENAI_API_KEY` | `OPENAI_API_URL` |
| Anthropic | `anthropic` | `ANTHROPIC_API_KEY` | `ANTHROPIC_API_URL` |
| Google Vertex AI | `google-vertex` | `GOOGLE_VERTEX_CREDENTIAL_FILE` ou `GOOGLE_APPLICATION_CREDENTIALS`; opcionais `GOOGLE_VERTEX_PROJECT_ID`, `GOOGLE_VERTEX_LOCATION` | `GOOGLE_VERTEX_API_URL` |
| Google AI Studio | `google-studio` | `GOOGLE_STUDIO_API_KEY` | `GOOGLE_STUDIO_API_URL` |
| Amazon Bedrock | `amazon` | `AWS_BEARER_TOKEN_BEDROCK`; opcional `AWS_BEDROCK_REGION` | `AWS_BEDROCK_API_URL` |
| Cloudflare Workers AI | `cloudflare` | `CLOUDFLARE_API_KEY` e `CLOUDFLARE_ACCOUNT_ID` | `CLOUDFLARE_API_URL` |
| DeepSeek | `deepseek` | `DEEPSEEK_API_KEY` | `DEEPSEEK_API_URL` |
| Cerebras | `cerebras` | `CEREBRAS_API_KEY` | `CEREBRAS_API_URL` |
| Groq | `groq` | `GROQ_API_KEY` | `GROQ_API_URL` |
| Together | `together` | `TOGETHER_API_KEY` | `TOGETHER_API_URL` |
| Fireworks | `fireworks` | `FIREWORKS_API_KEY` | `FIREWORKS_API_URL` |
| NVIDIA | `nvidia` | `NVIDIA_API_KEY` | `NVIDIA_API_URL` |
| MiniMax | `minimax` | `MINIMAX_API_KEY` | `MINIMAX_API_URL` |
| Moonshot / Kimi | `moonshot` ou `kimi` | `MOONSHOT_API_KEY` | `MOONSHOT_API_URL` |
| Z.AI | `zai` | `ZAI_API_KEY` | `ZAI_API_URL` |
| BytePlus | `byteplus` | `BYTEPLUS_API_KEY` | `BYTEPLUS_API_URL` |
| Alibaba Model Studio | `alibaba` | `ALIBABA_API_KEY`; opcional `ALIBABA_WORKSPACE_ID` | `ALIBABA_API_URL` |
| Featherless | `featherless` | `FEATHERLESS_API_KEY` | `FEATHERLESS_API_URL` |
| Hetzner | `hetzner` | `HETZNER_API_KEY` | `HETZNER_API_URL` |
| Meta | `meta` | `META_API_KEY`, caindo para `MODEL_API_KEY` quando ausente | `META_API_URL` |
| OpenCode Zen | `opencode-zen` | `OPENCODE_API_KEY` | `OPENCODE_ZEN_API_URL` |
| OpenCode Go | `opencode-go` | `OPENCODE_API_KEY` | `OPENCODE_GO_API_URL` |
| xAI | `xai` | `XAI_API_KEY` | `XAI_API_URL` |
| Inception Labs | `inception` | `INCEPTION_API_KEY` | `INCEPTION_API_URL` |
| Tinker | `tinker` | `TINKER_API_KEY` | `TINKER_API_URL` |
| Isoquant | `isoquant` | `ISOQUANT_API_KEY` | `ISOQUANT_API_URL` |
| Reflection | `reflection` | `REFLECTION_API_KEY` | `REFLECTION_API_URL` |
| Xiaomi MiMo | `xiaomi` | `XIAOMI_API_KEY` | `XIAOMI_API_URL` |
| OctoHub | `octohub` | `OCTOHUB_API_KEY` quando exigida | `OCTOHUB_API_URL` |
| WebWright | `webwright` | `WEBWRIGHT_API_KEY` | `WEBWRIGHT_API_URL` |
| Ollama | `ollama` | `OLLAMA_API_KEY` é opcional | `OLLAMA_API_URL` |
| Endpoint local compatível com OpenAI | `local` | `LOCAL_API_KEY` é opcional | `LOCAL_API_URL` |

O prefixo histórico `google:` não é aceito pela fábrica atual de provedores; use `google-vertex:` ou
`google-studio:`. O prefixo `kimi:` é um alias de `moonshot:` e usa `MOONSHOT_API_KEY`.

Para outro prefixo, siga o mesmo procedimento de exportar e ajustar o perfil acima, com a variável e o modelo correspondentes.
A atribuição do OpenRouter usa por padrão `Octomind` e `https://octomind.run` só quando as variáveis estão ausentes:

```bash
export OPENROUTER_APP_TITLE="My terminal assistant"
export OPENROUTER_HTTP_REFERER="https://example.com"
```

## Veja também

- [Configuração](03-configuration.pt-br.md) — perfis de modelo e precedência
- [Variáveis de ambiente](../reference/04-environment-variables.pt-br.md) — referência mais ampla de variáveis de execução
- [Compressão](08-compression.pt-br.md) — comportamento do perfil de compressão
