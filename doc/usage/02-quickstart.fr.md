# Démarrage rapide : prendre en main l’agent CLI Octomind

Installez Octomind, choisissez d’où viennent ses modèles et démarrez une session interactive. Apprenez ensuite les commandes du quotidien.

## Démarrer en deux commandes

```bash
# Install
curl -fsSL https://octomind.run/install.sh | bash

# Start an interactive session in the current directory
octomind
```

La première commande installe le binaire. La seconde équivaut à `octomind run`. Au premier lancement interactif,
avant qu’une configuration existe, il demande où obtenir les modèles :

| Choix | Ce qui se passe |
|--------|--------------|
| Hub Octomind (recommandé) | Lance la connexion par navigateur de `octomind login` et garde `octohub:auto` pour les deux modèles. Vous payez avec des crédits achetés à l’avance. |
| Un fournisseur de la liste | Demande toute clé manquante en saisie masquée, l’enregistre dans le `.env` utilisateur et vous laisse choisir les modèles. |
| `local` | Utilise un serveur de modèles sur cet ordinateur, à `localhost:11434` sauf si `LOCAL_API_URL` est définie. Ne demande aucune clé et liste les modèles de ce serveur. |
| Passer pour l’instant | Écrit la configuration par défaut sans changement (`octohub:auto`). |

Les fournisseurs dont la clé est déjà dans votre environnement sont listés en premier. Après le choix du modèle principal, la configuration demande si la
compression doit aussi l’utiliser ; répondez `n` pour lui choisir un modèle moins cher. Échap sur le premier
écran équivaut à passer.

Besydr, le programme qui vérifie le travail de l’agent, utilise deux modèles à lui, `octohub:auto` par défaut, qui ont besoin du hub. Octomind télécharge Besydr au démarrage de la première session. Si vous avez choisi votre propre fournisseur, relancez `octomind configure` ensuite : il demande alors `Set up Besydr's models now? [y/N]`, et `y` ouvre la configuration de Besydr.

Le démarrage charge ensuite l’agent par défaut, `assistant`, depuis un tap (un dépôt de définitions d’agents). Lancez
`octomind configure` pour changer de fournisseurs ou de modèles plus tard. Les exécutions non interactives (entrée en pipe, `--format`,
`--daemon`) créent la configuration par défaut sans rien demander.

La première utilisation d’un agent de tap télécharge sa définition et ses dépendances, elle exige donc un accès réseau. Une fois le prompt
affiché, demandez à Octomind d’examiner, d’expliquer, de modifier ou de vérifier le projet du répertoire où vous l’avez lancé.

## Apporter votre propre clé

Le hub est optionnel. Lancez `octomind configure`, choisissez votre fournisseur, saisissez la clé et choisissez les modèles. Voir
[Fournisseurs d’IA](04-providers.fr.md#apporter-vos-propres-clés) pour définir la clé et les modèles à la main.

## Essayer une première tâche

Saisissez une demande à l’invite de la session :

```text
Explain how this project is structured and identify the best starting point for a new contributor.
```

Octomind peut utiliser les outils activés pour le rôle actif. Vérifiez les outils actuels avant de demander des modifications de fichiers, des commandes
shell ou une délégation ; la définition téléchargée de l’agent détermine ceux que vous obtenez :

```text
/mcp
```

## Commandes de session essentielles

| Commande | Rôle |
|---------|---------|
| `/help` | Liste les commandes de session |
| `/info` | Affiche les détails de session, de tokens et de coût |
| `/status [agents\|monitors\|jobs]` | Affiche l’activité en arrière-plan |
| `/model <provider:model>` | Change le modèle de la session |
| `/image <path>` | Joint une image au message suivant |
| `/done` | Compresse la conversation maintenant (avec le plugin Besydr, lance aussi l’extraction des leçons) |
| `/clear` | Vide le terminal |
| `/copy [scope]` | Copie la dernière réponse, ou `assistant`/`user`/`all` |
| `/reply [N]` | Cite une réponse antérieure dans le prompt pour y répondre point par point ; `>` en début de ligne choisit des lignes |
| `/exit` | Quitte la session ; `Ctrl+D` quitte aussi la saisie interactive |

Par exemple, vérifiez ce que la session a consommé, compressez-la, puis quittez :

```text
/help
/info
/status
/done
/exit
```

Voir [Sessions](05-sessions.fr.md) pour des exemples de changement de modèle et de pièces jointes images.

## Choisir un rôle ou un agent de tap

L’argument positionnel optionnel de `octomind run` est un tag :

- Un nom comme `developer` démarre l’agent de tap de ce nom depuis les taps configurés, sauf si une entrée locale `[[roles]]` porte le même nom ; le rôle local est prioritaire.
- Un tag `<namespace>:<variant>` démarre une variante d’un tap privé, par exemple `acme:reviewer`. Les taps regroupent les agents par espaces de noms : `developer` est l’agent de base de l’espace `developer`, et `acme:default` est l’agent de base `acme`. Une variante inexistante produit une erreur qui liste les variantes de l’espace. Pour spécialiser un agent, on ajoute normalement une compétence, pas une variante : [Compétence ou variante](../integration/04-tap-system.fr.md#compétence-ou-variante).

```bash
# Configured default tag
octomind

# Registry agent
octomind run developer
```

Un nom sélectionne un rôle local configuré, sinon un agent de tap. Voir [Rôles](06-roles.fr.md) pour un exemple complet de rôle local et le [Système
de taps](../integration/04-tap-system.fr.md) pour la façon dont Octomind recherche un nom.

## Nommer et reprendre des sessions

```bash
# Create a named session, or resume it when it already exists
octomind run --name my-feature

# Resume a named session
octomind run --resume my-feature

# Open the interactive recent-session picker
octomind run --resume

# Resume the most recent session for this working directory
octomind run --resume-recent
```

## Exécuter en mode non interactif

Avec `--format`, `octomind run` lit le prompt sur stdin au lieu d’ouvrir une invite de session. Utilisez `plain` pour du texte ou
`jsonl` pour des événements. L’argument positionnel est le tag de l’agent, passez donc le prompt par stdin :

```bash
echo "Explain the authentication module" | \
  octomind run developer --format plain

echo "List TODO items" | \
  octomind run developer --format jsonl
```

Un stdin en pipe sélectionne aussi le mode non interactif sans `--format`, en sortie plain. Un stdin vide est une erreur.

## Questions fréquentes

**Pourquoi le démarrage exige-t-il un accès réseau ?** Octomind télécharge les définitions d’agents depuis le tap et peut installer leurs
dépendances. Les requêtes aux modèles doivent aussi atteindre votre fournisseur. Si la connexion échoue sur une machine sans écran :

```bash
octomind login --no-browser
```

**Pourquoi une commande dit-elle qu’aucune entrée n’a été fournie ?** Une exécution non interactive a besoin d’un prompt stdin non vide :

```bash
printf '%s\n' 'Summarize this project.' | octomind run --format plain
```

## Voir aussi

- [Configuration](03-configuration.fr.md) — personnaliser les modèles, rôles, outils et limites
- [Fournisseurs d’IA](04-providers.fr.md) — choisir le hub Octomind ou configurer des identifiants de fournisseur
- [Sessions](05-sessions.fr.md) — gérer les sessions interactives et persistantes
- [Outils MCP](07-mcp-tools.fr.md) — voir quels outils un agent peut utiliser
