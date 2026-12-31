# Superviseur : contrôles d’achèvement, planification et notes de boucle viennent désormais de Besydr

Octomind n’a plus de superviseur intégré : contrôles d’achèvement et d’appels d’outils, plans, notes de boucle et leçons viennent du plugin Besydr. Jusqu’à la version
31 de la configuration, ce travail, avec la condensation des longues sorties d’outils, faisait partie d’Octomind. **Besydr** est un programme distinct qu’Octomind
exécute comme plugin. Cette page explique comment Octomind liste et lance le plugin, ce qu’Octomind fait encore seul et où sont passés les anciens paramètres.

## Ce qu’est un plugin

Un plugin est un programme auquel Octomind envoie des événements (début de session, chaque prompt, avant et après les appels d’outils, fin
d’un tour) et dont Octomind applique les réponses. Le protocole est décrit dans [Plugins](../integration/05-plugins.fr.md) et
implémenté dans `src/plugins/`. Besydr est le seul plugin qu’une nouvelle configuration liste.

## Ce que fait Besydr

La documentation de Besydr décrit chaque partie, son interrupteur et ses limites :

- [Mécanismes](https://besydr.com/docs/mechanics) : le contrôle d’achèvement, l’admission des outils, la condensation des grandes sorties d’outils,
  le gestionnaire de plan, les notes de boucle et d’absence de progrès, les règles permanentes et les lignes supplémentaires dans `/info`.
- [Apprentissage](https://besydr.com/docs/learning) : les leçons d’une session à l’autre et la commande `/learning`. Voir aussi
  [Apprentissage entre sessions](13-learning.fr.md).
- [Configuration](https://besydr.com/docs/configuration) : tous les paramètres de Besydr, dont ses modèles.

Besydr est gratuit avec Octomind et n’y demande aucune licence.

## Comment Octomind liste et lance le plugin

Une nouvelle configuration a une entrée dans la clé racine `plugins`. C’est une table en ligne, la clé reste donc au-dessus du premier
en-tête `[table]` de `config.toml` :

```toml
plugins = [
	{ name = "besydr", type = "stdio", command = "besydr", args = ["connect"], install_manifest = "https://cdn.besydr.com/latest.json", install_key = "uU5IoojVdfJZj5/fU4JQE8CXnmYXNBGo5nyLgWcNNrw=" },
]
```

- `type = "stdio"` signifie qu’Octomind lance `besydr connect` et lui parle par l’entrée et la sortie standard. Cette commande
  rejoint le serveur Besydr partagé par tous vos clients et le démarre s’il ne tourne pas.
- Quand le programme `besydr` n’est pas installé, Octomind le télécharge à la première utilisation depuis la version signée que
  désigne `install_manifest`. La version doit être signée avec `install_key`, sinon rien n’est installé. Octomind ne met jamais
  à jour le programme tout seul.
- Clés de fournisseur : Besydr lit la clé du hub Octomind que stocke `octomind login`, un utilisateur connecté n’a donc rien à configurer.
  Sans cette connexion, ses deux modèles ont besoin d’un autre fournisseur et d’une autre clé : lancez `octomind configure`, choisissez votre fournisseur et répondez `y` à la question sur Besydr. D’ici là, Besydr est désactivé. Il n’envoie aucune requête de modèle, et chaque session indique à son démarrage ce qui manque.

Les configurations écrites avant la version 32 reçoivent cette entrée quand Octomind les met à niveau, sauf si elles listent déjà un plugin
nommé `besydr`.

## Le désactiver

Ajoutez `enabled = false` à l’entrée `besydr`, ou supprimez l’entrée. Octomind fonctionne alors comme une simple boucle d’agent. Il n’y a
plus d’interrupteur `supervisor.enabled`. Un plugin non listé, ou listé avec `enabled = false`, ne reçoit rien.

Pour désactiver certaines parties de Besydr (par exemple la condensation ou l’apprentissage), modifiez le fichier de configuration de Besydr, pas
celui d’Octomind.

## Ce qu’Octomind fait sans lui

Avec ou sans plugin, Octomind exécute toujours :

- la boucle d’agent, les outils et les serveurs MCP, les sessions et le suivi des coûts ;
- la compression des longues conversations, dont `/done` ;
- les règles de `.agents/guardrails.toml` (voir [Garde-fous](18-guardrails.fr.md)) ;
- le stockage et l’affichage du plan (`/plan`). L’agent n’a aucun outil pour modifier le plan ; un plugin le crée et le fait avancer ;
- la ligne d’état : l’agent termine chaque réponse par une ligne cachée qui indique son état, qu’Octomind lit et
  retire avant l’affichage ;
- un arrêt strict des boucles d’outils incontrôlées : quand `max_identical_rounds` tours d’outils d’affilée (par défaut `10`) répètent des appels et
  des résultats déjà vus depuis le dernier résultat nouveau, le tour se termine par un avis nommant l’appel répété. `0` désactive
  l’arrêt. C’est une clé racine de `config.toml`, et `-c max_identical_rounds=0` la fixe pour une exécution ;
- ses propres règles pour la compétence et la capacité qu’une demande active, l’agent qui reçoit une tâche déléguée et
  les résultats d’outils qu’une compression résume.

Octomind peut demander aux plugins un jugement sur l’activation des compétences, l’activation des capacités et la compression. Sans réponse,
le résultat de la règle s’applique. La correspondance automatique des agents ne demande pas de jugement de plugin. Voir
[Plugins : judge](../integration/05-plugins.fr.md#judge).

Sans le plugin, il n’y a ni contrôle d’achèvement, ni contrôle d’admission des outils, ni apprentissage entre sessions, ni condensation des
sorties d’outils, ni gestionnaire de plan.

## Quand le plugin ne fonctionne pas

Quand le plugin ne répond pas à un événement, Octomind continue sans cette réponse et met un avis en file. Un plugin
occupé n’est pas considéré comme mort : tant qu’il travaille à une réponse, il le dit à Octomind, qui continue d’attendre, au plus
une heure. Après trois événements sans réponse d’affilée, le plugin est mis en pause 30 secondes puis réessayé avec l’événement
suivant. Chaque essai raté double la pause, jusqu’à 10 minutes ; un événement auquel il répond y met fin, avec l’avis
`plugin 'besydr' answers again`. Une connexion fermée est rouverte avant l’événement suivant. Un plugin qui
ne peut pas du tout démarrer est désactivé pour cette session, et la session suivante réessaie.

Octomind affiche un tel avis sur la sortie d’erreur standard, et seulement quand celle-ci est un terminal et que le format de sortie n’est
pas `jsonl`. Un plugin en pause ou qui n’a pas pu démarrer est aussi signalé là où les avis ne s’affichent pas :
`octomind run` affiche l’avis comme une erreur sur la sortie d’erreur, y compris avec `--format jsonl` ou quand la sortie d’erreur va
vers un fichier, et les serveurs ACP et WebSocket écrivent la même ligne dans leur fichier journal. La session continue sans le
plugin jusqu’à ce qu’il réponde de nouveau.

## Où sont passés les anciens paramètres

La version 32 de la configuration a retiré les tables `[supervisor]` (avec toutes ses sous-tables) et `[decision]` de
`config.toml`. Leurs paramètres vivent désormais dans le fichier de configuration de Besydr, décrit sur
[la page de configuration de Besydr](https://besydr.com/docs/configuration).

Quand Octomind met une configuration à niveau, il enregistre les tables supprimées telles quelles dans
`besydr-carry/supervisor.toml`, dans le dossier qui contient `config.toml`. Besydr lit ce fichier une fois, à sa première exécution,
et reprend les paramètres correspondants dans son propre fichier de configuration. Deux autres valeurs migrent lors de la même mise à niveau :

- `supervisor.max_identical_rounds` devient la clé racine `max_identical_rounds`.
- `supervisor.enabled = false` devient `enabled = false` sur l’entrée du plugin `besydr`.

Les surcharges en ligne de commande comme `-c supervisor.gate.enabled=false` ne désignent plus aucun paramètre d’Octomind. Le modèle
`[decision]` a disparu aussi, et la commande `octomind evaluate` avec lui : Octomind n’a pas de modèle d’évaluation propre, et
Besydr rend les jugements.

Les leçons qu’Octomind avait apprises auparavant sont importées par Besydr à sa première exécution.

## Voir aussi

- [Apprentissage entre sessions](13-learning.fr.md)
- [Garde-fous](18-guardrails.fr.md)
- [Efficacité en tokens](16-token-efficiency.fr.md)
- [Référence de configuration](../reference/03-config-reference.fr.md)
