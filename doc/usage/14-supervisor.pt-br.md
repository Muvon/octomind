# Supervisor: verificações de conclusão, planejamento e notas de loop agora vêm do Besydr

O Octomind não tem mais um supervisor embutido: verificações de conclusão, de chamadas de ferramenta, planos, notas de
loop e lições vêm do Besydr. Até a versão 31 da configuração, esse trabalho, junto com a condensação de saídas longas
de ferramenta, fazia parte do Octomind. O **Besydr** é um programa separado que o Octomind roda como plugin. Esta
página diz como o Octomind lista e inicia o plugin, o que o Octomind ainda faz sozinho e para onde foram as
configurações antigas.

## O que é um plugin

Um plugin é um programa ao qual o Octomind envia eventos (início de sessão, cada prompt, antes e depois de chamadas de ferramenta, o fim de
um turno) e cujas respostas o Octomind aplica. O protocolo é descrito em [Plugins](../integration/05-plugins.pt-br.md) e
implementado em `src/plugins/`. O Besydr é o único plugin que uma configuração nova lista.

## O que o Besydr faz

A documentação do próprio Besydr descreve cada parte, seu interruptor e seus limites:

- [Mecânicas](https://besydr.com/docs/mechanics): a verificação de conclusão, a admissão de ferramentas, a condensação de saídas grandes,
  o gerente de planos, as notas de loop e de falta de progresso, as regras permanentes e as linhas extras em `/info`.
- [Aprendizado](https://besydr.com/docs/learning): lições entre sessões e o comando `/learning`. Veja também
  [Aprendizado entre sessões](13-learning.pt-br.md).
- [Configuração](https://besydr.com/docs/configuration): toda configuração do Besydr, incluindo os modelos dele.

O Besydr é gratuito com o Octomind e não precisa de licença ali.

## Como o Octomind lista e inicia o plugin

Uma configuração nova tem uma entrada na chave raiz `plugins`. É uma tabela inline, para que a chave fique acima do primeiro
cabeçalho `[table]` do `config.toml`:

```toml
plugins = [
	{ name = "besydr", type = "stdio", command = "besydr", args = ["connect"], install_manifest = "https://cdn.besydr.com/latest.json", install_key = "uU5IoojVdfJZj5/fU4JQE8CXnmYXNBGo5nyLgWcNNrw=" },
]
```

- `type = "stdio"` significa que o Octomind inicia `besydr connect` e conversa com ele pela entrada e saída padrão. Esse comando
  entra no servidor Besydr compartilhado por todos os seus clientes e o inicia quando não está rodando.
- Quando o programa `besydr` não está instalado, o Octomind o baixa no primeiro uso da release assinada que
  `install_manifest` indica. A release precisa ser assinada com `install_key`, ou nada é instalado. O Octomind nunca
  atualiza o programa sozinho.
- Chaves de provedor: o Besydr lê a chave do hub do Octomind que o `octomind login` guarda, então um usuário logado não configura nada.
  Sem esse login, os dois modelos dele precisam de outro provedor e outra chave: rode `octomind configure`, escolha
  o seu provedor e responda `y` à pergunta sobre o Besydr. Até lá o Besydr fica desligado. Ele não envia requisições a modelos, e cada sessão diz no início o
  que está faltando.

Configurações escritas antes da versão 32 ganham essa entrada quando o Octomind as atualiza, a menos que já listem um plugin
chamado `besydr`.

## Desligar

Adicione `enabled = false` à entrada `besydr`, ou remova a entrada. O Octomind então roda como um loop de agente simples. Não há mais
o interruptor `supervisor.enabled`. Um plugin não listado, ou listado com `enabled = false`, não recebe nada.

Para desligar partes isoladas do Besydr (por exemplo, a condensação ou o aprendizado), mude o arquivo de configuração do próprio Besydr, não o do
Octomind.

## O que o Octomind faz sem ele

Com ou sem plugin, o Octomind ainda roda:

- o loop do agente, ferramentas e servidores MCP, sessões e contabilidade de custo;
- a compressão de conversas longas, incluindo `/done`;
- as regras de `.agents/guardrails.toml` (veja [Guardrails](18-guardrails.pt-br.md));
- o armazenamento e a exibição do plano (`/plan`). O agente não tem ferramenta para mudar o plano; um plugin o cria e o avança;
- a linha de status: o agente termina cada resposta com uma linha oculta que informa o estado, que o Octomind lê e
  remove antes de exibir;
- uma parada rígida para loops de ferramenta descontrolados: quando `max_identical_rounds` rodadas seguidas (padrão `10`) repetem chamadas e
  resultados já vistos desde o último resultado novo, o turno termina com um aviso que nomeia a chamada repetida. `0` desliga
  a parada. É uma chave raiz do `config.toml`, e `-c max_identical_rounds=0` a define para uma execução;
- as próprias regras sobre qual skill e qual capacidade um pedido ativa, qual agente recebe uma tarefa delegada e
  quais resultados de ferramenta uma compressão resume.

O Octomind pode pedir julgamentos aos plugins sobre ativação de skill, ativação de capacidade e compressão. Sem resposta,
o resultado da própria regra vale. A associação automática de agentes não pede julgamento a plugin. Veja
[Plugins: julgamento](../integration/05-plugins.pt-br.md#judge).

Sem o plugin não há verificação de conclusão, checagem de admissão de ferramenta, aprendizado entre sessões, condensação de
saídas de ferramenta nem gerente de planos.

## Quando o plugin não funciona

Quando o plugin não responde a um evento, o Octomind segue sem a resposta e enfileira um aviso. Um plugin
ocupado não é dado como morto: enquanto trabalha numa resposta, ele avisa o Octomind, e o Octomind continua esperando, por no máximo
uma hora. Depois de três eventos sem resposta seguidos, o plugin é pausado por 30 segundos e tentado de novo no próximo
evento. Cada tentativa falha dobra a pausa, até 10 minutos; um evento respondido a encerra, com o aviso
`plugin 'besydr' answers again`. Uma conexão fechada é reaberta antes do próximo evento. Um plugin que
não pode ser iniciado fica desligado naquela sessão, e a sessão seguinte tenta de novo.

O Octomind imprime esse aviso no stderr, e só quando o stderr é um terminal e o formato de saída não é
`jsonl`. Um plugin pausado ou que não pôde ser iniciado também é informado onde avisos não aparecem:
`octomind run` imprime o aviso como erro no stderr, também com `--format jsonl` ou com o stderr redirecionado
para um arquivo, e os servidores ACP e WebSocket escrevem a mesma linha no arquivo de log. A sessão continua sem o
plugin até ele responder de novo.

## Para onde foram as configurações antigas

A versão 32 da configuração removeu as tabelas `[supervisor]` (com todas as subtabelas) e `[decision]` do
`config.toml`. As configurações delas agora ficam no arquivo de configuração do Besydr, descrito na
[página de configuração do Besydr](https://besydr.com/docs/configuration).

Quando o Octomind atualiza uma configuração, ele salva as tabelas removidas, sem alterações, em
`besydr-carry/supervisor.toml` na pasta que contém o `config.toml`. O Besydr lê esse arquivo uma vez, na primeira execução,
e passa as configurações correspondentes para o próprio arquivo. Mais dois valores mudam de lugar na mesma atualização:

- `supervisor.max_identical_rounds` vira a chave raiz `max_identical_rounds`.
- `supervisor.enabled = false` vira `enabled = false` na entrada do plugin `besydr`.

Sobrescritas de linha de comando como `-c supervisor.gate.enabled=false` não nomeiam mais uma configuração do Octomind. O modelo
`[decision]` também sumiu, e com ele o comando `octomind evaluate`: o Octomind não tem modelo de avaliação próprio, e o
Besydr responde aos julgamentos.

As lições que o Octomind aprendeu antes são importadas pelo Besydr na primeira execução.

## Veja também

- [Aprendizado entre sessões](13-learning.pt-br.md)
- [Guardrails](18-guardrails.pt-br.md)
- [Eficiência de tokens](16-token-efficiency.pt-br.md)
- [Referência de configuração](../reference/03-config-reference.pt-br.md)
