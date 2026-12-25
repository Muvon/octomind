# Déléguer du travail à des rôles de tap

Donnez au coordinateur le serveur d’orchestration et l’outil `orchestration:tap` : il lance des rôles installés en arrière-plan et
lit leurs réponses.

Pour démarrer un rôle installé, appelez `tap` :

```json
{"action": "run", "prompt": "Audit src/auth/ for security bugs. Do not edit files. Return file:line evidence and concrete failure scenarios."}
```

Octomind associe le prompt au meilleur agent installé et le démarre ; la réponse nomme le `role` et le
`title` retenus. Si aucun agent ne convient, `run` ne démarre rien et renvoie une erreur qui liste les plus proches. Si l’utilisateur ou vos
instructions précisent un rôle, passez directement ce nom exact dans `role`. Il n’a pas besoin de figurer dans les suggestions ; Tap
démarre le rôle demandé ou explique pourquoi il ne peut pas.

`run` démarre en arrière-plan et renvoie son ID. Quand il se termine, son résultat arrive dans votre session comme un nouveau
message étiqueté avec l’ID et le rôle. Utilisez ces arguments pour l’examiner, lui écrire, le reprendre ou l’arrêter :

```json
{"action": "list"}
```

Pendant que l’agent tourne, envoyez une suite pour son prochain tour disponible. Il continue le tour en cours
et reçoit le message en file dans la même conversation :

```json
{"action": "send", "session": "RUN_ID", "prompt": "Also check cancellation and report any uncovered races."}
```

Une fois terminé, utilisez `run` pour le reprendre :

```json
{"action": "run", "session": "RUN_ID", "prompt": "Recheck the highest-severity finding and report the evidence."}
```

```json
{"action": "stop", "session": "RUN_ID"}
```

Un agent qui déclare la capacité `orchestration` peut démarrer des copies de lui-même : mettez dans `role` son propre nom, ou omettez `role` quand il n’atteint aucun autre agent. Ajoutez `"readonly": true` pour démarrer une copie en lecture seule qui explore ou relit sans modifier de fichiers. Plusieurs copies en écriture peuvent tourner en même temps sur des fichiers disjoints. Une copie ne peut pas en démarrer d’autres.

`list` liste les exécutions de la session courante, pas le catalogue des rôles installés. Omettre `session` dans une suite démarre un
agent neuf. Reprendre un tap encore en cours renvoie une erreur d’occupation.

La correspondance a besoin que le modèle d’embedding local soit prêt, et `run` renvoie une erreur s’il échoue. Un prompt vague peut ne
correspondre à aucun agent. L’action `capability` est différente : elle active les outils dont votre prompt a besoin et ne démarre jamais d’agent.
Si rien ne correspond, elle renvoie une liste vide au lieu d’une erreur :

```json
{"action": "capability", "prompt": "I need to search the project's source code."}
```

## Créer un spécialiste pour une seule session

```json
{"action":"create","name":"summary","description":"Summarize supplied notes","system":"Return three bullets grounded in the notes.","tools":[]}
```

`create` renvoie un tag de la forme `<namespace>:<name>`. Un rôle de tap de base crée dans son propre espace de noms ; un rôle de votre configuration locale crée dans l’espace `personal`. Les variantes, copies et exécutions en lecture seule ne peuvent pas créer de rôles.

Lancez le tag renvoyé avec `{"action":"run","role":"RETURNED_TAG","prompt":"Summarize these notes: …"}`.
Le rôle est privé à la session qui l’a créé. Des outils omis signifient aucun outil. `tools` nomme les outils que le créateur peut appeler maintenant ; les outils des serveurs orchestration, runtime et local, ainsi que `code`, `search_tools`, `context`, ne peuvent pas être accordés. Le `model` optionnel remplace le modèle. Créer de nouveau le même nom dans la session remplace la définition.

Le tap personnel est un dossier local qu’Octomind possède à `<data dir>/personal-tap/`. Ce n’est pas un clone Git et il n’est jamais mis à jour depuis Git. Les rôles enregistrés y vivent à `agents/<namespace>/<name>.toml`.

Pour garder le rôle aux sessions suivantes, enregistrez-le dans le tap personnel. Aucune demande d’approbation n’est affichée :
`{"action":"persist","role":"RETURNED_TAG"}`.
Les sessions suivantes trouvent le rôle enregistré : `run` peut le faire correspondre et `role` peut le nommer. Un nouvel enregistrement écrase le précédent. Il est refusé quand un autre tap fournit ce tag.

Un rôle enregistré garde la liste d’outils fixe avec laquelle il a été créé. Pour changer son prompt ou ses outils, recréez-le sous le même nom puis enregistrez-le de nouveau dans le tap personnel. Un nom déjà enregistré dans le tap personnel peut être recréé ; la copie de session est utilisée jusqu’à son nouvel enregistrement.

Pour supprimer un rôle enregistré, utilisez `{"action":"unpersist","role":"RETURNED_TAG"}`. Seuls les rôles de votre propre espace de noms peuvent être supprimés.

Le répertoire de travail et le mode lecture seule appartiennent à l’exécution, pas à la définition.

## Voir aussi

- [Outils MCP](../usage/07-mcp-tools.fr.md)
- [Système de taps](../integration/04-tap-system.fr.md)
- [Rôles](../usage/06-roles.fr.md)
- [Workflows de développement personnalisés](03-custom-development-workflow.fr.md)
- [Webhooks pilotés par événements](02-event-driven-agent.fr.md)
