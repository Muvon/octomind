# Tarefas agendadas de agentes de IA e mensagens programadas

Use a ferramenta embutida `schedule` ou o comando `/schedule` para lembretes, verificações periódicas e trabalho de acompanhamento numa
sessão em execução. Este guia cobre o agendamento interativo, a operação como daemon e a retomada de agendamentos salvos.

## Primeiros passos

Inicie uma sessão interativa e adicione um lembrete direto:

```bash
octomind run --name project-monitor
```

```text
/schedule add when="in 5m" message="Remind me to check the build" description="Build reminder"
/schedule
```

Em uma sessão interativa da CLI, o seu papel recebe as ferramentas `schedule` e `monitor` do servidor `orchestration`, a
menos que o papel tenha sido criado com `tap create` ou que o seu `mcp.allowed_tools` global as exclua. Sessões não
interativas, ACP e WebSocket só dão o que o papel concede; o agente de tap padrão `assistant` inclui orchestration.
`/schedule` vai direto para o agendador, sem exigir que a IA chame uma ferramenta.

Na ferramenta de IA, `command="add"` exige `message`. Omitir `when` e `every` resulta, por padrão, num disparo único na próxima
ociosidade. Um `every` temporal, como `"10m"`, também exige `when` para definir o primeiro disparo.

## Agendar trabalho de acompanhamento

As transcrições a seguir ilustram prompts e argumentos de ferramentas de IA, não comandos de shell literais. Uma mensagem agendada
entra no inbox da sessão (a fila de mensagens pendentes) e é processada quando o loop de resposta puder tratá-la; não interrompe uma resposta do modelo em
andamento. Ela mantém metadados de origem do agendamento e não substitui a tarefa humana ativa.

### Básico: disparar na próxima ociosidade (padrão)

O agendamento mais simples não tem horário nenhum — dispara assim que a sessão fica ociosa (sem taps em execução nem jobs
de shell destacados):

```text
> When you're done with the current work, summarize everything we did today

AI calls: schedule(command="add",
          message="Summarize all changes made in this session today",
          description="Daily summary")

# 'when'/'every' omitted -> defaults to when="idle"
# Fires once the session becomes idle, then is removed
```

### Básico: lembretes com tempo

```text
> Schedule a reminder in 30 minutes to check the CI build

AI calls: schedule(command="add", when="in 30m",
          message="Check the CI build status and report any failures",
          description="CI build check")

# 30 minutes later, the message fires automatically
# AI processes it: reads CI status, reports results
```

### Agendamento por hora do dia

```text
> At 3pm, summarize everything we've done today

AI calls: schedule(command="add", when="3:00pm",
          message="Summarize all changes made in this session today",
          description="Daily summary")
```

Se o horário de hoje já passou, dispara amanhã.

### Data e hora absolutas

```text
> On March 30th at 10am, remind me to deploy the release

AI calls: schedule(command="add", when="2030-03-30 10:00",
          message="Time to deploy the release. Run the deployment checklist.",
          description="Release deployment")
```

### Repetir na ociosidade

Use `every="idle"` para disparar em **toda** ociosidade, não só na primeira:

```text
AI calls: schedule(command="add", every="idle",
          message="Remind me to commit; remove this schedule once I have committed.",
          description="Commit nudge")
# Re-fires each time the session returns to idle, until removed
```

O agendamento por ociosidade não pode ser combinado com um horário: passar um `when` temporal (por exemplo, `"in 5m"`) junto com
`every="idle"`, ou um `every` temporal junto com `when="idle"`, é rejeitado com um erro. Use a palavra idle nos
dois campos, ou omita o que não precisa.

### Verificações recorrentes

Use `every` para uma repetição nativa em vez de pedir ao modelo que crie um novo disparo único a cada vez:

```json
{
  "command": "add",
  "when": "in 10m",
  "every": "10m",
  "message": "Check the CI build status. Report failures. If the build is finished, list schedules and remove the entry described as CI watch.",
  "description": "CI watch"
}
```

O papel precisa de ferramentas que consigam inspecionar o seu serviço de CI. O agendamento fornece a mensagem de acompanhamento, não essas ferramentas.
Repetições mantêm um ID estável e continuam até serem removidas ou mudadas para disparo único. Se o processamento atrasar, o próximo
disparo pula os intervalos perdidos em vez de soltar uma rajada de recuperação. Inclua uma condição de parada em toda tarefa recorrente.

Para saída de processo ao vivo, use a ferramenta `monitor` em vez de um timer; veja [Agente orientado a eventos](02-event-driven-agent.pt-br.md).
Jobs de shell destacados já entregam a conclusão pelo inbox.

## Gerenciar agendamentos

Use os IDs retornados por `list`; os IDs desta transcrição são exemplos para trocar pelos seus.

```text
> What's scheduled?

AI calls: schedule(command="list")
# Shows all pending entries with IDs, trigger times, and countdown

> Cancel the deployment reminder

AI calls: schedule(command="remove", id="abc12345")

> Push the build check back to 20 minutes

AI calls: schedule(command="edit", id="def67890", when="in 20m")

> Stop the daily standup reminder from repeating, but keep its next firing

AI calls: schedule(command="edit", id="ghi13579", every="none")
# every="none" (or every="off") clears the interval, turning a recurring entry into a one-shot
```

### Controle direto: comando com barra `/schedule`

As mesmas operações estão disponíveis como comando de sessão, então você pode listar, adicionar, editar e remover agendamentos sem passar
pela IA:

```text
/schedule
/schedule add message="summarize what we just did"
/schedule add when="in 5m" message="check the build"
/schedule add when="9am" message="standup" every="24h" description="daily"
/schedule add every="idle" message="Remind me to commit; remove this schedule once I have committed."
/schedule edit abc12345 when="in 1h"
/schedule edit abc12345 every="none"
/schedule remove abc12345
```

Valores com várias palavras precisam de aspas (`when="in 1h 30m"`, `message='hello world'`). Veja [Comandos de
sessão](../reference/02-session-commands.pt-br.md) para a referência completa.

## Manter um daemon rodando

Combine com o modo daemon para workflows automatizados de longa duração. Se você está seguindo o início rápido, saia da
sessão interativa antes de reutilizar o nome dela:

```text
/exit
```

```bash
# Keep this process running; send follow-up messages from another terminal.
printf '%s\n' 'Wait for my monitoring instructions.' | \
  octomind run assistant --name project-monitor --daemon --format jsonl
```

Depois envie uma mensagem de preparo pelo socket da sessão com `octomind send`:

```bash
octomind send --name project-monitor \
  'Schedule a reminder in 30 minutes, repeating every 30 minutes, to review project progress. Stop when I ask.'
```

A IA pode adicionar uma entrada com `when="in 30m"` e `every="30m"`. Uma sessão `--daemon` fica viva independentemente da
fila de agendamentos, então continua disparando entradas indefinidamente. Veja [Daemon e hooks](../integration/03-daemon-and-hooks.pt-br.md)
para saber como `octomind send` alcança uma sessão em execução.

## Persistência e perguntas comuns

**Os agendamentos rodam depois que eu fecho o Octomind?** Não. Mudanças e disparos de agendamento gravam, em melhor esforço, um `SCHEDULE_SNAPSHOT`
no log comprimido `.jsonl.zst` da sessão. Retomar restaura o snapshot legível mais recente, mas nenhum trabalho roda enquanto o
processo está parado. Retome pelo nome:

```bash
octomind run --resume project-monitor
```

**Por que uma execução por pipe não termina?** Sem `--daemon`, uma execução não interativa espera enquanto restarem agendamentos, monitores, execuções de tap,
ou jobs de shell destacados. Um agendamento recorrente pode, portanto, mantê-la viva indefinidamente.
Sessões interativas e execuções em daemon continuam vivas independentemente da fila de agendamentos. Remova repetições indesejadas usando o
ID de `/schedule` ou `schedule(command="list")`.

**Por que `every="10m"` é rejeitado?** Adicione `when="in 10m"` para o primeiro disparo. Não combine um horário com
`every="idle"`, nem `when="idle"` com um intervalo temporal. Use `24h` para um dia; `1d`, `1w` e `10min` são inválidos.

**Por que uma repetição por ociosidade continua gerando prompts?** Ela pode disparar de novo depois que a própria resposta termina; é um loop autônomo,
não um timer. Remova-a ou use `edit ... every="none"` para deixar só o próximo disparo por ociosidade.

**Posso transformar uma entrada temporal numa entrada de ociosidade?** Sim, `edit` aceita `when="idle"`. Se a entrada se
repete por um intervalo de tempo, passe também `every="idle"` ou `every="none"`:

```text
/schedule edit abc12345 when="idle"
/schedule edit def67890 when="idle" every="idle"
```

**Qual fuso horário é usado?** O fuso local do processo em execução. Um horário do dia no passado vai para amanhã; uma
data e hora absoluta no passado já está vencida. Horários locais que não possam ser resolvidos de forma única são rejeitados.

ACP e WebSocket também têm monitores de agendamento/inbox que entregam entradas temporais e de ociosidade. Mantenha a
conexão/processo da sessão vivos; o agendamento não é um serviço cron externo.

## Referência de formatos de tempo

| Formato | Exemplo | Descrição |
|--------|---------|-------------|
| Ociosidade | `idle` | Dispara na próxima vez que a sessão estiver ociosa (sem taps ou jobs de shell em execução) |
| Imediato | `now` | Dispara no próximo tick do agendador |
| Relativo | `in 5m` | Minutos a partir de agora |
| Relativo | `in 2h` | Horas a partir de agora |
| Relativo | `in 1h30m` | Horas e minutos combinados |
| Relativo | `in 90s` | Segundos a partir de agora |
| Relativo | `in 2h 30m 10s` | Combinação completa (espaços opcionais) |
| Hora de hoje | `9am` | Hora simples, formato de 12 horas (minutos/segundos valem 0 por padrão) |
| Hora de hoje | `15:30` | Formato de 24 horas (amanhã se já passou) |
| Hora de hoje | `3:30pm` | Formato de 12 horas (amanhã se já passou) |
| Absoluto | `2030-03-30 15:30` | Data e hora exatas |

Durações relativas aceitam só **h** (horas), **m** (minutos) e **s** (segundos), em qualquer combinação (`90s`, `10m`,
`1h30m`, `2h 30m 10s`). Não há unidade de dia ou semana — `1d` é inválido.

O campo `every` de entradas repetidas usa a mesma gramática de duração `h`/`m`/`s` (por exemplo, `every="10m"`,
`every="1h30m"`); dispara primeiro em `when` e depois repete nesse intervalo. `every="idle"` repete a cada ociosidade.

Implementação: [comandos e entrega de agendamentos](../../src/mcp/orchestration/schedule/core.rs), [leitura de tempo e
repetições](../../src/mcp/orchestration/schedule/storage.rs) e [leitura do comando com
barra](../../src/session/chat/session/commands/schedule.rs).

## Veja também

- [Comandos de sessão](../reference/02-session-commands.pt-br.md)
- [Daemon e hooks](../integration/03-daemon-and-hooks.pt-br.md)
- [Agente orientado a eventos](02-event-driven-agent.pt-br.md)
- [Desenvolvimento de longa duração](08-long-running-development.pt-br.md)
