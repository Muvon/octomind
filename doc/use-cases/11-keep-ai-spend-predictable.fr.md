# Poser des points de contrôle de dépense sur chaque tâche

Fixez des points de contrôle de dépense par requête et par session pour que chaque tâche d’agent ait un coût visible et prévisible dans
Octomind.

## Le problème

Vous lancez une petite tâche et laissez l’agent travailler, puis constatez que les nouvelles tentatives et les suites d’outils ont coûté plus que
prévu. Un seul solde de compte ne dit pas quelle demande a causé la hausse. Il vous faut un seuil par requête,
un point de contrôle de session et un moyen de comparer les coûts de tâches individuelles.

## Ce que vous allez mettre en place

- [Les seuils de dépense et l’inspection de la configuration](../reference/03-config-reference.fr.md).
- [Des profils de modèle par rôle](../usage/06-roles.fr.md) et [des correspondances de modèles par tap](../integration/04-tap-system.fr.md).
- [`/usage`, `/info` et `/report`](../reference/02-session-commands.fr.md) pour la comptabilité du compte et de la session.
- [Des réglages de maintien du cache](../usage/08-compression.fr.md) qui évitent les pings à vide dans cet exemple.
- Un [outil local](../usage/17-local-tools.fr.md) pour un petit point de contrôle observable sur une suite d’outil.

## Prérequis

Utilisez un shell Unix avec Python 3.11 ou plus récent. L’exemple utilise `octohub:auto` et votre connexion Octomind existante.
Git est nécessaire la première fois qu’un tap est résolu. Vérifiez chaque prérequis :

```bash
octomind --version
octomind login
python3 --version
git --version
```

Si une connexion existe déjà, la commande indique que vous êtes déjà connecté. Aucun serveur MCP externe n’est requis : vous créerez le seul
outil de projet utilisé dans le parcours.

## Étapes

### 1. Créer une configuration séparée pour l’exercice

Gardez ce terminal ouvert pendant les étapes. La surcharge d’environnement sélectionne une configuration générée complète
sous le projet de démonstration ; elle ne déplace pas votre connexion enregistrée. Les fichiers de configuration de ce répertoire fusionnent.

```bash
mkdir "$HOME/octomind-spend-demo"
cd "$HOME/octomind-spend-demo"
mkdir -p .agents/tools spend-tap/agents/spend-brief
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
octomind config --show
```

### 2. Définir les points de contrôle et les profils de modèle

Enregistrez le bloc entier dans `.octomind-config/90-budget.toml`. Les clés racine doivent précéder tout en-tête de table.
Les valeurs en USD ci-dessous sont des seuils d’exercice, pas des estimations du coût d’une tâche donnée.

La ligne `plugins` remplace l’entrée `besydr` générée par une entrée désactivée : le plugin fait ses propres appels au modèle, qui
se mêleraient à cette comparaison. Les entrées fusionnent par `name`, et la dernière l’emporte.

Le seuil de session demande s’il faut continuer après que le coût cumulé depuis son dernier point de contrôle a atteint 1 $.
Accepter réinitialise ce point. Le seuil de requête arrête la suite de l’exécution à une limite contrôlée après 0,10 $
accumulés depuis le début de la demande utilisateur en cours. Mettre l’un ou l’autre à `0.0` le désactive.

```toml
max_session_spending_threshold = 1.0
max_request_spending_threshold = 0.10
cache_keepalive_enabled = false
auto_capabilities = false
plugins = [{ name = "besydr", type = "stdio", command = "besydr", enabled = false }]

[model]
name = "octohub:auto"
reasoning_effort = "medium"
max_tokens = 1024
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300

[taps]
"spend-brief" = "octohub:auto"

[[roles]]
name = "budget"
system = "Answer briefly. When asked to call budget_probe, call it once and report its result."
welcome = "Budget exercise ready."

[roles.model]
name = "octohub:auto"
reasoning_effort = "medium"
max_tokens = 512
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300

[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:*"]
```

### 3. Ajouter un agent de tap avec une correspondance de modèle indépendante

Enregistrez `spend-tap/agents/spend-brief/default.toml`. C’est un tap local que vous rédigez, aucun agent distant non publié n’est donc supposé.
Son manifeste omet le profil de modèle du rôle : la correspondance `[taps]` ci-dessus choisit son nom de modèle, et il hérite des autres paramètres
du profil principal. Le rôle simple `budget` a au contraire son propre profil à 512 tokens de sortie.

```toml
[[roles]]
name = "spend_brief"
system = "Give concise answers. Use budget_probe once when the user requests it."
welcome = "Brief-answer exercise ready."

[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:*"]
```

Enregistrez le tap, puis validez. Une surcharge `--model` à l’exécution l’emporte sur le choix du rôle ; un nom de modèle de rôle l’emporte sur
la correspondance de tap ; la correspondance de tap l’emporte sur le nom du modèle principal. Les deux exemples utilisent ici la passerelle connectée.

```bash
octomind tap tutorial/spend ./spend-tap
octomind config --validate
```

### 4. Installer la sonde de point de contrôle

Ce script n’a aucune dépendance externe. Son nom de fichier devient le nom de l’outil sous le serveur synthétique `local`.
La première requête au modèle peut demander cet outil ; le traitement de son résultat atteint les contrôles de dépense avant un autre
appel au modèle.

```bash
cat > .agents/tools/budget_probe <<'EOF'
#!/usr/bin/env python3
# @description Return a fixed marker for the spending checkpoint exercise.

print("PROBE OK")
EOF
chmod +x .agents/tools/budget_probe
.agents/tools/budget_probe
octomind run budget
```

### 5. Comparer l’usage du compte aux requêtes individuelles

Envoyez chaque ligne séparément et attendez la réponse avant la suivante. `/usage` récupère les dépenses et quotas de votre
compte Octomind ; ce n’est pas un total par session et il ne résume pas les factures de comptes fournisseurs indépendants.
`/info` inclut le coût et les tokens de la session. `/report` lit le journal de session et groupe coûts et usage d’outils par requête.

Cherchez les deux requêtes dans le rapport. Les montants exacts en dollars dépendent de la comptabilité réelle du fournisseur ; aucun montant fixe
n’est attendu. Le maintien du cache est désactivé et le plugin Besydr est coupé pour cette comparaison isolée.

```text
/mcp full
/usage
Call budget_probe once, then report its result in one sentence.
Explain the difference between a request threshold and a session threshold in two sentences.
/info
/report
/exit
```

### 6. Observer un seuil de requête bas

Enregistrez `.octomind-config/99-probe.toml`. Son nom de fichier, plus tardif, remplace le seuil de requête de l’étape 2.
Ce seuil positif minuscule fait du premier tour d’outil facturé un candidat à l’arrêt avant sa suite.
Il ne rend pas le premier appel au modèle gratuit et ne le plafonne pas à l’avance.

```toml
max_request_spending_threshold = 0.000000001
```

Démarrez une session neuve pour charger la nouvelle configuration :

```bash
octomind config --validate
octomind run budget
```

Si le premier appel a un coût positif enregistré et appelle l’outil, cherchez
`REQUEST SPENDING THRESHOLD EXCEEDED` et l’avis de suite d’outil annulée. Une réponse en texte seul ou un enregistrement
à coût nul n’établissent pas que ce point de contrôle s’est déclenché. Examinez le schéma de l’outil et refaites la demande explicite d’outil.

```text
Call budget_probe exactly once. Wait for its result before answering.
/report
/exit
```

### 7. Rétablir le seuil de requête de travail

Remplacez `.octomind-config/99-probe.toml` par ce document de surcharge complet au niveau racine :

```toml
max_request_spending_threshold = 0.10
```

Lancez l’agent de tap pour une tâche non interactive. L’argument optionnel est un nom d’agent ; le message arrive par stdin.

```bash
printf '%s\n' 'Call budget_probe once and report its result.' | octomind run spend-brief --format plain
```

## Vérifier que ça marche

Validez la configuration fusionnée, puis examinez les réglages enregistrés et le résumé de démarrage :

```bash
octomind config --validate
python3 -c 'import tomllib; print(tomllib.load(open(".octomind-config/99-probe.toml", "rb")))'
octomind config --show
```

Cherchez une configuration valide et `max_request_spending_threshold` égal à `0.1` dans la sortie Python.
`config --show` est un résumé choisi, pas un vidage TOML complet : il n’affiche pas tous les champs de budget ou de maintien du cache.
Avec un chemin de configuration personnalisé, le chemin affiché peut rester le chemin par défaut ; continuez d’utiliser le chemin exporté ci-dessus.
L’avis de seuil de l’étape 6 est le contrôle de comportement, tandis que `/report` fournit les coûts de requêtes observés.

Ces seuils utilisent les coûts déjà enregistrés aux points de contrôle. Les requêtes en cours peuvent dépasser, et une seule réponse
finale n’atteint pas forcément un contrôle de suite d’outil. Ce ne sont pas des réservations prépayées par tâche. Le travail en arrière-plan d’un plugin
et les services externes indépendants n’entrent pas non plus dans un plafond strict commun.

## Variantes

- Avec votre propre identifiant OpenAI, vérifiez `test -n "$OPENAI_API_KEY"` et utilisez `openai:gpt-5.6-sol` comme nom de modèle
  du rôle ou de la correspondance `"spend-brief"`. Suivez la [mise en place des fournisseurs](../usage/04-providers.fr.md) ; comparez les rapports mesurés.
- Retirez la surcharge `plugins` pour relancer le plugin Besydr sur les tâches qui ont besoin de contrôles d’achèvement, puis incluez ses
  appels au modèle dans votre comparaison de dépense. Voir [Plugin Besydr](../usage/14-supervisor.fr.md).
- Activez `cache_keepalive_enabled = true` seulement si vous voulez des rafraîchissements de cache chez les fournisseurs pris en charge ; le budget de pings est
  dérivé du tarif du modèle et s’arrête tout seul. Les fournisseurs sans politique de maintien sont ignorés.

## Dépannage

**La facture dépasse le seuil.** Le contrôle utilise le coût accumulé, pas un devis de la requête suivante. Baissez le seuil,
réduisez les limites de sortie et examinez les suites d’outils et les services distincts. Ne l’utilisez pas comme plafond de facturation du fournisseur.

**Le tap utilise un autre modèle que prévu.** Vérifiez le rôle résolu avec `/role` et `/info`. Le profil de modèle de rôle d’un manifeste
peut remplacer `[taps]`, et `--model` peut remplacer les deux. Les correspondances de tap n’acceptent que des chaînes de noms de modèles.

**Il n’y a aucun usage de compte.** Relancez `octomind login` si `/usage` indique que vous n’êtes pas connecté. Des clés de fournisseurs
indépendantes peuvent faire tourner des sessions sans compte Octomind, mais leurs factures restent hors de cette commande.

**Le maintien du cache ne produit aucun ping.** Il exige un fournisseur éligible, un instantané de conversation exploitable et assez de temps
d’inactivité avant la limite finie. L’activer ne garantit ni un succès de cache ni une économie ; comparez les rapports de sessions réels.

## Voir aussi

- [Référence de configuration](../reference/03-config-reference.fr.md)
- [Rôles](../usage/06-roles.fr.md)
- [Système de taps](../integration/04-tap-system.fr.md)
- [Commandes de session](../reference/02-session-commands.fr.md)
- [Compression et maintien du cache](../usage/08-compression.fr.md)
- [Outils locaux](../usage/17-local-tools.fr.md)
- [Fournisseurs](../usage/04-providers.fr.md)
