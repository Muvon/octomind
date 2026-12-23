# Démarrage rapide : prendre en main l’agent CLI Octomind

Installez Octomind, choisissez d’où viennent ses modèles et démarrez une session interactive. Apprenez ensuite les commandes dont vous avez besoin
au quotidien.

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
| Hub Octomind (recommandé) | Lance la connexion par navigateur de `octomind login` et garde `octohub:auto` pour les trois modèles. |
| Un fournisseur de la liste | Demande toute clé manquante en saisie masquée, l’enregistre dans le `.env` utilisateur et vous laisse choisir les modèles. |
| `local` | Utilise un serveur de modèles sur cet ordinateur, à `localhost:11434` sauf si `LOCAL_API_URL` est définie. Ne demande aucune clé et liste les modèles de ce serveur. |
| Passer pour l’instant | Écrit la configuration par défaut sans changement (`octohub:auto`). |

Les fournisseurs dont la clé est déjà dans votre environnement sont listés en premier. Après le choix du modèle principal, la configuration demande si la
compression doit aussi l’utiliser ; répondez `n` pour lui choisir un modèle moins cher. Échap sur le premier
écran équivaut à passer.

Le démarrage résout ensuite l’agent de tap `assistant` par défaut. Lancez `octomind configure` pour changer de fournisseurs ou de modèles
plus tard. Les exécutions non interactives (entrée en pipe, `--format`, `--daemon`) créent la configuration par défaut sans rien demander.

La première utilisation d’un agent de tap récupère son manifeste et ses dépendances, elle exige donc un accès réseau. Une fois le prompt
affiché, demandez à Octomind d’examiner, d’expliquer, de modifier ou de vérifier le projet du répertoire où vous l’avez lancé.

## Apporter votre propre clé

Le hub est optionnel. Lancez `octomind configure`, choisissez votre fournisseur, saisissez la clé et choisissez les modèles. Voir
[Fournisseurs d’IA](04-providers.fr.md#bring-your-own-keys) pour définir la clé et les modèles à la main.

## Essayer une première tâche

Saisissez une demande à l’invite de la session :

```text
Explain how this project is structured and identify the best starting point for a new contributor.
```

Octomind peut utiliser les outils activés pour le rôle actif. Examinez les outils actuels avant de demander des modifications de fichiers, des commandes
shell ou une délégation ; le manifeste récupéré d’un tap détermine les capacités disponibles :

```text
/mcp
```

## Commandes de session essentielles

| Commande | Rôle |
|---------|---------|
| `/help` | Affiche les commandes du rôle actif |
| `/info` | Affiche les détails de session, de tokens et de coût |
| `/status [agents\|monitors\|jobs]` | Affiche l’activité en arrière-plan |
| `/model <provider:model>` | Change le modèle de la session |
| `/image <path>` | Joint une image au message suivant |
| `/done` | Force la compression du contexte (avec le plugin Besydr, lance aussi l’extraction des leçons) |
| `/clear` | Vide le terminal |
| `/copy [scope]` | Copie la dernière réponse, ou `assistant`/`user`/`all` |
| `/reply [N]` | Cite une réponse antérieure dans le prompt pour y répondre point par point ; `>` en début de ligne choisit des lignes |
| `/exit` | Quitte la session ; `Ctrl+D` quitte aussi la saisie interactive |

Par exemple, examinez une session, terminez une tâche, puis quittez :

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
- Un tag `<namespace>:<variant>` démarre une variante d’un tap privé, par exemple `acme:reviewer`. Les taps regroupent les agents par espaces de noms : `developer` est l’agent de base de l’espace `developer`, et `acme:default` est l’agent de base `acme`. Une variante inexistante produit une erreur qui liste les variantes de l’espace. Une spécialité est une compétence, et une variante est l’exception : [Compétence ou variante](../integration/04-tap-system.fr.md#skill-or-variant).

```bash
# Configured default tag
octomind

# Registry agent
octomind run developer
```

Un nom sélectionne un rôle local configuré, sinon un agent de tap. Voir [Rôles](06-roles.fr.md) pour un exemple complet de rôle local et le [Système
de taps](../integration/04-tap-system.fr.md) pour la résolution dans le registre.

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

`--format` fait passer `octomind run` en fonctionnement piloté par stdin. Utilisez `plain` pour du texte ou `jsonl` pour des événements. L’argument
positionnel est le tag de l’agent, passez donc le prompt par stdin :

```bash
echo "Explain the authentication module" | \
  octomind run developer --format plain

echo "List TODO items" | \
  octomind run developer --format jsonl
```

Un stdin en pipe sélectionne aussi le mode non interactif sans `--format`, en sortie plain. Un stdin vide est une erreur.

## Questions fréquentes

**Pourquoi le démarrage exige-t-il un accès réseau ?** La résolution des taps récupère les définitions d’agents et peut installer des dépendances ; les requêtes
aux modèles exigent aussi l’accès au fournisseur choisi. Si la connexion échoue sur une machine sans écran :

```bash
octomind login --no-browser
```

**Pourquoi une commande dit-elle qu’aucune entrée n’a été fournie ?** Une exécution non interactive a besoin d’un prompt stdin non vide :

```bash
printf '%s\n' 'Summarize this project.' | octomind run --format plain
```

## Voir aussi

- [Configuration](03-configuration.fr.md) — personnaliser les modèles, rôles, outils et limites
- [Fournisseurs d’IA](04-providers.fr.md) — choisir OctoHub ou configurer des identifiants de fournisseur
- [Sessions](05-sessions.fr.md) — gérer les sessions interactives et persistantes
- [Outils MCP](07-mcp-tools.fr.md) — comprendre la surface d’outils
