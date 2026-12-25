# Ajouter un moteur : connecter un autre programme de développement à Octomind

Connectez un programme de développement pour que tous les clients d’`octomind server` puissent y exécuter des sessions. Un programme qui parle l’Agent Client Protocol demande un fichier Rust, une ligne de tableau, des conversations enregistrées et des tests ; aucun client ne change.

Un **moteur** est le programme qui répond à une session. Octomind en est un, et pilote cinq moteurs externes : Claude Code, Codex, Antigravity, OpenCode et Pi. Ce qu’un client en voit se trouve dans [Moteurs externes](../integration/06-outside-engines.fr.md).

L’**Agent Client Protocol (ACP)** est du JSON-RPC sur l’entrée et la sortie d’un programme. Ici, Octomind est le client et le programme est l’agent. Quand un éditeur exécute `octomind acp`, c’est l’inverse ; ce code est dans `src/acp/` et n’a rien à voir avec cette page.

## Comment les parties s’assemblent

```mermaid
flowchart LR
    client["App"] <-->|"WebSocket frames"| session["Session<br/>engine_session.rs"]
    session <-->|"requests, events"| driver["Driver<br/>acp/ or claude.rs"]
    driver <-->|"the program's own protocol<br/>over stdin and stdout"| program["Coding program"]
    session --> translate["Translator<br/>translate.rs"]
    program -->|"starts"| pipe["octomind engine-tools"]
    pipe <-->|"local socket"| tools["Tool server<br/>tools.rs"]
```

| Partie | Fichier | Ce qu’elle sait |
|------|------|---------------|
| Tableau des moteurs | `src/engine/mod.rs` | L’id, le nom et les programmes de chaque moteur, et le pilote qui l’exécute. Définit aussi ce qui circule entre la session et le pilote : `Launch`, `Request` et `Event` |
| Processus | `src/engine/process.rs` | Le démarrage et l’arrêt d’un programme, son environnement, la dernière ligne de sa sortie d’erreur |
| Pilote ACP | `src/engine/acp/mod.rs` | Le protocole partagé par tous les programmes ACP |
| Dialecte | `src/engine/acp/<id>.rs` | Ce qu’un programme ACP fait à sa façon |
| Pilote Claude Code | `src/engine/claude.rs` | Le flux de lignes JSON propre à Claude Code |
| Traducteur | `src/engine/translate.rs` | La transformation des événements en trames connues des clients. Assemble le texte et raccourcit les longues étapes |
| Serveur d’outils | `src/engine/tools.rs` | La mise à disposition du programme des outils des serveurs MCP de la session |
| Session | `src/websocket/engine_session.rs` | Les tours, l’arrêt, la reprise, les programmes inactifs, l’enregistrement sur disque |

Seuls un pilote ou un dialecte peuvent savoir quel programme tourne. Si un nouveau programme semble demander un changement dans le traducteur ou la session, l’événement qu’il signale est probablement le mauvais.

Un tour se déroule ainsi :

1. La session démarre le programme avec un `Launch` : dossier, instructions, serveur d’outils, modèle, effort, et l’id de la conversation à poursuivre, s’il y en a une.
2. Elle envoie `Request::Prompt`.
3. Le pilote signale des `Event` : `Text`, `Thought`, `Step`, `Question`. Une `Step` est toujours envoyée en entier, dans son état actuel.
4. `Event::TurnEnded` clôt le tour avec un résultat et les tokens. La session envoie la trame `cost`.

Le pilote envoie `Event::Conversation` dès que le programme a la conversation sur disque. À partir de là, la session peut arrêter le programme à tout moment et poursuivre plus tard grâce à cet id.

Les outils atteignent chaque programme de la même manière. Le programme démarre `octomind engine-tools` comme serveur MCP local. Cette commande ne fait que transmettre des octets au serveur en marche, qui effectue l’appel. Son adresse et un token secret sont dans son environnement.

## Ce qu’un programme doit savoir faire

| Exigence | Pourquoi |
|-------------|-----|
| Recevoir des messages sur stdin et répondre sur stdout, pendant plus d’un tour | Un programme sert une conversation jusqu’à ce qu’il soit inactif et que sa mémoire soit nécessaire |
| Travailler sans demander d’autorisation, par une option, un réglage ou un mode | Il se peut que personne ne soit là pour répondre. S’il demande quand même, la personne reçoit la question |
| Accepter au démarrage un serveur MCP local et des instructions supplémentaires | Les deux appartiennent à la session. Ils ne doivent pas être écrits dans les réglages de la personne |
| Dire quand un tour se termine | Chaque client attend la trame `cost` |
| Arrêter un tour en 5 secondes | Passé ce délai, Octomind arrête le programme |
| Poursuivre une conversation dans un nouveau processus, grâce à un id | Les programmes inactifs sont arrêtés, et les serveurs redémarrent |
| Distinguer une connexion absente et un compte épuisé des autres erreurs | Les clients proposent une issue différente pour chacun |
| Être prêt pour le premier message en 120 secondes | Passé ce délai, le tour échoue |
| Quitter quand son stdin se ferme | Il dispose de 3 secondes, puis ses processus sont arrêtés |

Un programme à qui il manque une de ces capacités peut quand même fonctionner si une option ou un petit adaptateur y supplée. Pi n’a aucun moyen de recevoir des outils et des instructions par ACP, `acp/pi.rs` le démarre donc par un script de lancement qui les ajoute.

## Étapes pour un programme qui parle ACP

### 1. Écrire le dialecte

Créez `src/engine/acp/<id>.rs` avec un type qui implémente `Dialect`, et déclarez le module en tête de `src/engine/acp/mod.rs`. `opencode.rs` est le plus court pour commencer. Quatre méthodes n’ont pas de valeur par défaut :

| Méthode | Ce qu’il faut retourner |
|--------|----------------|
| `prepare` | Ajoute des arguments, des variables d’environnement et des fichiers à la commande. Si le programme a besoin d’un fichier pendant qu’il tourne, retournez son `TempPath` : le fichier est supprimé à la fin du programme. `instructions_file` dans `src/engine/mod.rs` y écrit nos instructions |
| `effort_option` | L’id du réglage d’effort de raisonnement du programme |
| `describe` | Le nom, le serveur MCP et les arguments d’une étape. Retournez `octo` (`SERVER_NAME`) comme serveur pour nos propres outils, afin que les clients voient le vrai |
| `failure_kind` | `SignIn`, `Limit` ou `SessionLost` pour une erreur signalée par le programme, ou `None` |

Les clients peuvent afficher un libellé à eux pour les noms qu’ils connaissent. Codex et Antigravity signalent donc `shell`, `view`, `edit` et `agent` pour ce qui correspond ; Claude Code, OpenCode et Pi gardent leurs propres noms d’outils.

Ne redéfinissez les autres que là où un enregistrement montre que la valeur par défaut est fausse :

| Méthode | À redéfinir quand le programme |
|--------|------------------------------|
| `takes_system_prompt` | accepte des instructions dans la requête qui ouvre la conversation |
| `session_meta` | veut quelque chose à lui dans le `_meta` de cette requête |
| `sign_in` | doit recevoir l’ordre d’utiliser une clé de l’environnement |
| `startup_text` | accueille par un texte sur lui-même avant sa première réponse |
| `can_resume` | a `session/load` mais pas `session/resume` |
| `full_access_mode` | obtient l’accès complet par un mode de session |
| `output_meta`, `raw_output` | place la sortie d’une étape ailleurs que dans son contenu |
| `exit_code` | signale une commande en échec comme terminée |
| `was_stopped` | signale une commande arrêtée comme terminée |
| `failure_in_text` | signale une erreur comme partie de la réponse |
| `output_includes_thought` | compte les pensées comme des tokens de sortie |
| `turn_running` | annonce le début et la fin d’un tour qu’il a lancé lui-même |
| `own_turn_silence` | lance de tels tours sans le dire |
| `outlives_turn` | termine son tour alors qu’une étape continue |
| `unnamed_text_is_remark` | envoie les remarques de son adaptateur comme texte sans id de message |

Expliquez le pourquoi dans un commentaire à chaque redéfinition. La prochaine version du programme la rendra peut-être inutile.

### 2. Ajouter la ligne

Ajoutez le moteur à `ENGINES` dans `src/engine/mod.rs` :

```rust
Engine {
	id: "opencode",
	name: "OpenCode",
	programs: &["opencode"],
	driver: Driver::Acp(&acp::opencode::OpenCode),
},
```

`id` circule sur le réseau et figure dans l’enregistrement de la session, il ne peut donc plus changer. `name` est ce que les gens lisent dans les erreurs. La première entrée de `programs` est démarrée ; toutes doivent être dans le `PATH` pour que le moteur soit considéré comme installé. La capacité `engine_<id>_v1`, la vérification à `session` et les erreurs découlent de la ligne.

### 3. Enregistrer des conversations

Les tests rejouent des conversations avec le programme. Enregistrez-les à partir du programme lui-même : ce qu’un adaptateur envoie diffère souvent de sa documentation.

Enregistrez ceci sous `record.mjs`. Il exécute un programme et note chaque ligne dans les deux sens :

```js
// record.mjs: node record.mjs <transcript> <program> [arguments]
import { spawn } from 'node:child_process';
import { createWriteStream } from 'node:fs';
import { createInterface } from 'node:readline';

const [file, program, ...args] = process.argv.slice(2);
const transcript = createWriteStream(file, { flags: 'a' });
const child = spawn(program, args, { stdio: ['pipe', 'pipe', 'inherit'] });

function pass(from, to, direction) {
  const lines = createInterface({ input: from });
  lines.on('line', (line) => {
    transcript.write(`${direction} ${line}\n`);
    to.write(`${line}\n`);
  });
  lines.on('close', () => to.end());
}
pass(process.stdin, child.stdin, '>');
pass(child.stdout, process.stdout, '<');
child.on('exit', (code) => { process.exitCode = code ?? 1; });
```

Placez un script portant le nom du programme dans un dossier à part, par exemple `/tmp/record/codex-acp`, et rendez-le exécutable :

```sh
#!/bin/sh
exec node /tmp/record.mjs /tmp/codex-shell.jsonl /usr/local/bin/codex-acp "$@"
```

Démarrez le serveur avec ce dossier en tête de son `PATH`, et envoyez les messages avec le [client du guide d’intégration](../integration/06-outside-engines.fr.md#a-complete-client) :

```bash
PATH="/tmp/record:$PATH" octomind server
```

Dans le résultat, `>` marque une ligne envoyée par Octomind et `<` une ligne revenue :

```text
> {"jsonrpc":"2.0","id":"…","method":"session/prompt","params":{"sessionId":"…","prompt":[{"type":"text","text":"steps"}]}}
< {"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"…","update":{"sessionUpdate":"tool_call",…}}}
```

Avant d’ajouter un enregistrement à `tests/fixtures/engines/`, lisez-le ligne par ligne. Retirez les clés, les tokens, les noms de compte et les chemins de votre machine, et coupez les longues listes comme celle des modèles. Gardez les lignes dont le test a besoin, inchangées et dans l’ordre.

Les tests partagés de `src/engine/acp/mod_tests.rs` attendent ces fichiers pour chaque programme :

| Fichier | Ce qui a été demandé |
|------|----------------|
| `<id>-shell.jsonl` | Exécuter `echo out-line; echo err-line >&2; pwd` |
| `<id>-fail.jsonl` | Exécuter une commande qui écrit `boom` et quitte avec le code 3 |
| `<id>-edit.jsonl` | Écrire `notes.txt` avec les lignes `one`, `two` et `three`, le lire et changer une ligne |
| `<id>-mcp.jsonl` | Appeler l’outil `spike_echo` d’un serveur MCP nommé `spike` avec `{"text":"hello mcp"}` |
| `<id>-quota.jsonl` | N’importe quel message, avec un compte épuisé |

Enregistrez aussi ce que le programme sait faire d’autre : une question, un tour arrêté, une clé refusée, une pensée, une commande qui continue après le tour. Pour obtenir à volonté une clé refusée ou un compte vide, pointez le programme vers un petit serveur local qui répond comme l’API de l’éditeur.

### 4. Ajouter les tests

- Ajoutez le programme à `PROGRAMS` dans `src/engine/acp/mod_tests.rs`. Les cinq enregistrements ci-dessus tournent alors pour lui.
- Ajoutez un test pour chaque méthode redéfinie, avec l’enregistrement qui l’a rendue nécessaire.
- Mettez à jour la liste des ids dans `src/engine/mod_tests.rs`.

```bash
cargo test engine
```

Les tests de la session elle-même dans `src/websocket/engine_session_tests.rs` utilisent `tests/fixtures/engine_stub.py`, un script qui sert de doublure à `claude` et `codex-acp`. Un nouveau programme ACP n’y demande rien.

### 5. Essayer le programme

Lancez un serveur que vous avez compilé avec le vrai programme et le client. Envoyez un message, faites-lui modifier un fichier, arrêtez-le pendant une commande, redémarrez le serveur et envoyez un autre message à la même session, appelez un outil d’un serveur MCP, et démarrez-le une fois sans connexion. Un enregistrement ne montre rien des délais, ni rien de l’effet d’un redémarrage.

## Un pilote à soi

Un programme a besoin de son propre pilote quand ACP n’est pas disponible ou pas permis. Claude Code est pour l’instant le seul cas. Son adaptateur ACP est construit sur l’Agent SDK d’Anthropic, et Anthropic ne permet pas à d’autres produits de proposer sans accord une connexion avec un abonnement Claude par [ce SDK](https://code.claude.com/docs/en/agent-sdk/overview). Octomind exécute donc Claude Code lui-même, dans son mode de flux.

Un tel pilote est un module à côté de `claude.rs` avec deux fonctions, une variante de `Driver`, et une branche pour chacune dans `Engine::run` :

- `prepare` ajoute des arguments, des variables d’environnement et des fichiers à la commande.
- `converse` lit les requêtes et la sortie du programme jusqu’à ce que l’une des deux s’arrête, et envoie des événements.

Les événements sont les mêmes que pour ACP. Le pilote doit aussi :

- échouer avec `START_TIMEOUT` si le programme ne devient pas prêt ;
- répondre une fois à chaque `Request::SetModel` et `Request::SetEffort` ;
- signaler `Event::TurnStarted` avant les événements d’un tour que personne n’a demandé ;
- retourner `Ended::Silent` quand le programme ferme sa sortie. La session affiche alors la dernière ligne de sa sortie d’erreur.

Écrivez plutôt un adaptateur vers ACP si d’autres clients pourraient aussi s’en servir.

## Liste de contrôle

- [ ] Le dialecte ou le pilote est le seul code qui nomme le programme.
- [ ] L’accès complet est défini à chaque démarrage, y compris quand une conversation continue.
- [ ] Rien n’est écrit dans les réglages de la personne, et le token du serveur d’outils n’est pas dans les arguments d’une commande : tout utilisateur de la machine peut les lire.
- [ ] Une connexion absente, un compte épuisé et une conversation perdue donnent chacun leur propre code.
- [ ] Une commande en échec est une étape en échec, avec son code de sortie.
- [ ] Un arrêt termine le tour en 5 secondes, et le message suivant fonctionne.
- [ ] Un appel à l’un de nos outils peut durer des minutes. Relevez la limite du programme s’il en a une.
- [ ] La mémoire du programme après un tour est mesurée. Si elle dépasse 640 Mio, relevez `ENGINE_MEMORY_KIB` dans `src/websocket/engine_session.rs`.
- [ ] Les cinq enregistrements et les tests sont là, sans données privées.
- [ ] Les tableaux de [Serveur WebSocket](../integration/01-websocket-server.fr.md#outside-engines) et [Moteurs externes](../integration/06-outside-engines.fr.md) contiennent le programme.

## Voir aussi

- [Architecture](02-architecture.fr.md) : la place des moteurs dans l’arborescence des sources.
- [Compiler depuis les sources](01-building-from-source.fr.md) : compilation, tests et vérifications.
- [Serveur WebSocket](../integration/01-websocket-server.fr.md) : les trames produites par le traducteur.
- [Agent Client Protocol](https://agentclientprotocol.com) : le site du protocole.
