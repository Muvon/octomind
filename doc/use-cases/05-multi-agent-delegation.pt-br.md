# Delegue trabalho a papéis de tap

Conceda ao coordenador o servidor de orquestração e a ferramenta `orchestration:tap` para rodar papéis instalados em
segundo plano e ler as respostas.

Para iniciar um papel instalado, chame `tap`:

```json
{"action": "run", "prompt": "Audit src/auth/ for security bugs. Do not edit files. Return file:line evidence and concrete failure scenarios."}
```

O Octomind escolhe o agente instalado que melhor corresponde ao prompt e o inicia; a resposta nomeia o `role` e o
`title` escolhidos. Se nenhum agente servir, `run` não inicia nada e retorna um erro que lista os mais próximos. Se o usuário ou as suas
instruções especificarem um papel, passe esse nome exato direto em `role`. Ele não precisa aparecer nas sugestões; o Tap
inicia o papel pedido ou informa por que não consegue.

`run` inicia em segundo plano e retorna o ID. Quando termina, o resultado chega à sua sessão como uma mensagem nova
rotulada com o ID e o papel. Use estes argumentos para inspecionar, enviar mensagens, retomar ou parar:

```json
{"action": "list"}
```

Enquanto o agente está rodando, envie um acompanhamento para o próximo turno disponível dele. Ele continua trabalhando no turno atual
e recebe a mensagem enfileirada na mesma conversa:

```json
{"action": "send", "session": "RUN_ID", "prompt": "Also check cancellation and report any uncovered races."}
```

Depois que ele terminar, use `run` para retomá-lo:

```json
{"action": "run", "session": "RUN_ID", "prompt": "Recheck the highest-severity finding and report the evidence."}
```

```json
{"action": "stop", "session": "RUN_ID"}
```

Um agente que declara a capacidade `orchestration` pode iniciar cópias de si mesmo: defina `role` com o próprio nome, ou omita `role` quando ele não alcança nenhum outro agente. Adicione `"readonly": true` para iniciar uma cópia somente leitura que explora ou revisa sem mudar arquivos. Várias cópias com escrita podem rodar ao mesmo tempo em arquivos disjuntos. Uma cópia não pode iniciar outras cópias.

`list` lista as execuções da sessão atual, não o catálogo de papéis instalados. Omitir `session` num acompanhamento inicia um
agente novo. Retomar um tap ainda em execução retorna um erro de ocupado.

A correspondência precisa que o modelo de embeddings local esteja pronto, e `run` retorna um erro se ele falhar. Um prompt
vago pode não corresponder a nenhum agente. A ação `capability` é diferente: ela ativa as ferramentas de que o seu prompt
precisa e nunca inicia um agente. Se nada corresponder, retorna uma lista vazia em vez de um erro:

```json
{"action": "capability", "prompt": "I need to search the project's source code."}
```

## Criar um especialista para uma sessão

```json
{"action":"create","name":"summary","description":"Summarize supplied notes","system":"Return three bullets grounded in the notes.","tools":[]}
```

`create` retorna uma tag no formato `<namespace>:<name>`. Um papel base de tap cria no próprio namespace; um papel da sua configuração local cria no namespace `personal`. Variantes, cópias e execuções somente leitura não podem criar papéis.

Rode a tag retornada com `{"action":"run","role":"RETURNED_TAG","prompt":"Summarize these notes: …"}`.
O papel é privado da sessão que o criou. Ferramentas omitidas significam nenhuma ferramenta. `tools` nomeia ferramentas que o criador consegue chamar agora; ferramentas dos servidores de orquestração, runtime e local, além de `code`, `search_tools` e `context`, não podem ser concedidas. O `model` opcional sobrescreve o modelo. Criar o mesmo nome de novo na sessão substitui a definição.

O tap pessoal é uma pasta local que o Octomind possui em `<data dir>/personal-tap/`. Não é um clone Git e nunca é atualizado pelo Git. Papéis salvos ficam nele em `agents/<namespace>/<name>.toml`.

Para guardar o papel para sessões futuras, salve-o no tap pessoal. Nenhum pedido de aprovação é mostrado:
`{"action":"persist","role":"RETURNED_TAG"}`.
Sessões futuras acham o papel salvo: `run` pode selecioná-lo e `role` pode nomeá-lo. Salvar de novo sobrescreve o salvamento anterior. É recusado quando outro tap fornece essa tag.

Um papel salvo mantém a lista fixa de ferramentas com que foi criado. Para mudar o prompt ou as ferramentas, crie-o de novo com o mesmo nome e salve outra vez. Um nome já salvo no tap pessoal pode ser criado de novo; a cópia da sessão é usada até ser salva outra vez.

Para apagar um papel salvo, use `{"action":"unpersist","role":"RETURNED_TAG"}`. Só papéis do seu próprio namespace podem ser apagados.

O diretório de trabalho e o modo somente leitura pertencem à execução, não à definição.

## Veja também

- [Ferramentas MCP](../usage/07-mcp-tools.pt-br.md)
- [Sistema de taps](../integration/04-tap-system.pt-br.md)
- [Papéis](../usage/06-roles.pt-br.md)
- [Workflows de desenvolvimento personalizados](03-custom-development-workflow.pt-br.md)
- [Webhooks orientados a eventos](02-event-driven-agent.pt-br.md)
