# Aprendizado entre sessões: memória de agente que atravessa sessões

O aprendizado entre sessões guarda como lições as correções e regras que você dá a um agente e acrescenta ao contexto dele as que se aplicam
a um pedido posterior. O Octomind não faz mais isso sozinho. O plugin Besydr
o faz. Esta página diz como obtê-lo, como desligá-lo e para onde foram as configurações.

## De onde vem

O Besydr é um programa separado que o Octomind roda como plugin. Uma configuração nova o lista na chave raiz `plugins`, e o
Octomind baixa o programa no primeiro uso quando ele não está instalado. Veja [Supervisor](14-supervisor.pt-br.md) para como o Octomind
lista e inicia o plugin e o que acontece quando ele falha.

O aprendizado vem ligado por padrão no Besydr. As páginas do próprio Besydr cobrem o que é guardado, como as lições são extraídas, recuperadas e
aposentadas, e como inspecioná-las:

- [Aprendizado](https://besydr.com/docs/learning): tipos de lição, escopo, armazenamento, recuperação, retenção e regras geradas.
- [Configuração](https://besydr.com/docs/configuration): as configurações `[learning]` e `[learning.evolution]`.

## Comandos

Com o Besydr conectado, o plugin registra `/learning` na sessão, com os subcomandos `list`, `show`, `delete`,
`clear` e `evolution`. Eles estão listados na página do Besydr acima. Sem o plugin, o Octomind não tem o comando
`/learning`, e o comando oculto `octomind distill` sumiu.

A extração ainda acompanha sua sessão: `/done` pede ao Octomind que compacte a conversa, e o Octomind avisa o plugin
antes de compactar qualquer coisa.

## Desligar

Para desligar só o aprendizado, defina `[learning] enabled = false` no arquivo de configuração do Besydr. Para desligar o Besydr
inteiro, defina `enabled = false` na entrada `plugins` dele no `config.toml`, ou remova a entrada. Sem plugin, o Octomind
não guarda nada entre sessões por conta própria.

## Para onde foram as configurações

As tabelas `[supervisor.learning]` saíram do `config.toml` a partir da versão 32 da configuração. Quando o Octomind atualiza uma
configuração, ele salva as tabelas removidas, sem alterações, em `besydr-carry/supervisor.toml` na pasta que contém o
`config.toml`. O Besydr lê esse arquivo uma vez, na primeira execução, e passa as configurações correspondentes para o próprio
arquivo de configuração.

As lições que o Octomind aprendeu antes são importadas pelo Besydr na primeira execução. Daí em diante as lições ficam no
diretório de dados do Besydr.

## Veja também

- [Supervisor](14-supervisor.pt-br.md)
- [Skills](15-skills.pt-br.md)
- [Guardrails](18-guardrails.pt-br.md)
- [Comandos de sessão](../reference/02-session-commands.pt-br.md)
- [Referência de configuração](../reference/03-config-reference.pt-br.md)
