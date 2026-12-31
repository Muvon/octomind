# Se connecter avec Octomind : identifiez les gens sur votre site

Permettez aux gens de se connecter à votre site ou application avec le compte Octomind qu’ils ont déjà. Vous obtenez leur profil public, pas leur e-mail. Ce profil comprend un identifiant permanent, un nom d’utilisateur, un nom, une courte description et une image. L’accès que vous recevez ne peut ouvrir ni leurs agents, ni leurs conversations, ni leurs fichiers, ni leur argent.

Vous n’avez besoin ni d’une clé API, ni d’un secret client, ni de notre approbation. Votre site se décrit dans un petit fichier JSON. Le déroulement est le flux standard par code d’autorisation d’OAuth 2.1 avec PKCE : la personne donne son accord sur notre page, revient sur la vôtre avec un code à usage unique, et votre serveur échange ce code contre le profil. PKCE est un secret à usage unique qui lie le code à la visite du navigateur qui l’a demandé.

## Comment se déroule une connexion

```mermaid
sequenceDiagram
    participant P as Person
    participant S as Your site
    participant O as Octomind
    P->>S: presses "Sign in with Octomind"
    S->>P: sends them to octomind.run/app/connect
    P->>O: signs in and agrees to share the public profile
    O->>P: sends them back to your site with a code
    P->>S: arrives with the code
    S->>O: trades the code for an access token
    S->>O: asks for the profile
    O->>S: id, username, name, description, picture
    S->>P: signed in
```

Une personne sans compte Octomind peut en créer un en chemin, gratuitement, avec un code reçu par e-mail. Une personne sans nom d’utilisateur en choisit un avant de donner son accord.

## Le fichier qui décrit votre site

Placez un fichier JSON sur votre site, à une adresse `https` qui ne change pas. Cette adresse est votre `client_id`.

```json
{
  "client_id": "https://example.com/oauth/client.json",
  "client_name": "Example",
  "client_uri": "https://example.com",
  "redirect_uris": ["https://example.com/auth/callback"],
  "grant_types": ["authorization_code"],
  "response_types": ["code"],
  "token_endpoint_auth_method": "none"
}
```

- `client_id` est exactement l’adresse du fichier lui-même, 255 caractères au maximum, avec un chemin après le domaine et sans port.
- `client_name` est ce que la personne lit sur notre page, 100 caractères au maximum.
- `redirect_uris` énumère toutes les adresses vers lesquelles nous pouvons renvoyer la personne, 10 au maximum. Elles sont comparées caractère par caractère.
- Le fichier est public, de 10 Ko au maximum, et répond avec le statut 200 sans redirection.

Nous gardons une copie du fichier pendant une heure : une modification peut donc mettre ce temps à prendre effet.

### Pendant le développement

Votre ordinateur n’a pas d’adresse `https` publique : enregistrez donc une fois une application de test et utilisez le `client_id` de la réponse :

```bash
curl -X POST https://api.octomind.run/oauth/register \
  -H 'Content-Type: application/json' \
  -d '{"client_name":"Example (local)","redirect_uris":["http://localhost:3000/auth/callback"]}'
```

Le `http` non chiffré n’est accepté que pour `localhost`, `127.0.0.1` et `[::1]`. Le port peut différer de celui enregistré.

## Étape 1 : envoyez la personne vers Octomind

Générez deux valeurs aléatoires pour chaque connexion et conservez-les là où seul ce navigateur peut les rapporter, par exemple dans un cookie `HttpOnly` :

- `state`, qui prouve que la réponse appartient à cette visite ;
- `code_verifier`, de 43 à 128 lettres, chiffres ou `-._~`.

Redirigez ensuite le navigateur vers `https://octomind.run/app/connect` avec ces paramètres :

| Paramètre | Valeur |
|-----------|--------|
| `response_type` | `code` |
| `client_id` | l’adresse de votre fichier JSON |
| `redirect_uri` | l’une de vos `redirect_uris` |
| `scope` | `profile`, et rien d’autre |
| `state` | votre valeur aléatoire |
| `code_challenge` | le SHA-256 de `code_verifier`, en base64url sans `=` |
| `code_challenge_method` | `S256` |

Demandez `profile` seul. Tout autre scope transforme la requête en demande d’accès aux agents de la personne, et notre page l’interroge alors à ce sujet à la place.

## Étape 2 : récupérez la personne au retour

Elle revient sur votre `redirect_uri` avec `code`, `state` et `iss`. Avant d’utiliser le code, vérifiez que `state` est la valeur que vous avez conservée et que `iss` vaut `https://api.octomind.run`. Si la personne a refusé, vous recevez `error=access_denied` au lieu d’un code.

Échangez le code dans les 60 secondes. Il ne fonctionne qu’une fois :

```bash
curl -X POST https://api.octomind.run/oauth/token \
  -d grant_type=authorization_code \
  -d client_id=https://example.com/oauth/client.json \
  -d redirect_uri=https://example.com/auth/callback \
  -d code=CODE \
  -d code_verifier=CODE_VERIFIER
```

La réponse contient un `access_token` valable une heure et un `refresh_token` valable 30 jours.

## Étape 3 : lisez le profil

```bash
curl https://api.octomind.run/oauth/userinfo -H 'Authorization: Bearer ACCESS_TOKEN'
```

```json
{
  "sub": "ACCOUNT_ID",
  "username": "ada",
  "name": "Ada Lovelace",
  "bio": "I write programs for machines that do not exist yet.",
  "avatar_url": "https://cdn.example/avatars/picture.webp"
}
```

| Champ | Signification |
|-------|---------------|
| `sub` | L’identifiant permanent du compte. Utilisez-le pour reconnaître la personne. |
| `username` | Son nom public, unique à tout instant. La personne peut le changer ou le supprimer, et quelqu’un d’autre peut le prendre plus tard. `null` s’il n’y en a pas. |
| `name` | Le nom qu’elle souhaite voir affiché, ou `null`. |
| `bio` | Jusqu’à 160 caractères à son sujet, ou une chaîne vide. |
| `avatar_url` | Une image WebP carrée de 256 pixels, ou `null`. |

**Ne reconnaissez jamais une personne à son `username`.** Quiconque reprend un nom d’utilisateur libéré accéderait au compte de l’ancien titulaire sur votre site. Les noms et les descriptions sont écrits par des personnes : échappez-les avant de les insérer dans du HTML.

Ouvrez maintenant votre propre session pour `sub`. Si vous n’avez plus besoin du profil, rendez l’accès :

```bash
curl -X POST https://api.octomind.run/oauth/revoke -d token=REFRESH_TOKEN
```

## Exemple en JavaScript

Il fonctionne sur tout serveur doté de `fetch` et `crypto` standard, comme Node.js 20, Bun, Deno ou Cloudflare Workers. La conservation de `state` et `verifier` entre les deux fonctions vous revient.

```js
const API = 'https://api.octomind.run';
const CLIENT_ID = 'https://example.com/oauth/client.json';
const REDIRECT_URI = 'https://example.com/auth/callback';

const base64url = (bytes) =>
  btoa(String.fromCharCode(...bytes)).replaceAll('+', '-').replaceAll('/', '_').replaceAll('=', '');
const randomValue = () => base64url(crypto.getRandomValues(new Uint8Array(32)));

// Redirect the browser to `url`; keep `state` and `verifier` for the way back.
export async function startSignIn() {
  const state = randomValue();
  const verifier = randomValue();
  const hash = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(verifier));
  const url = new URL('https://octomind.run/app/connect');
  url.search = new URLSearchParams({
    response_type: 'code',
    client_id: CLIENT_ID,
    redirect_uri: REDIRECT_URI,
    scope: 'profile',
    state,
    code_challenge: base64url(new Uint8Array(hash)),
    code_challenge_method: 'S256'
  }).toString();
  return { url: url.toString(), state, verifier };
}

// `query` is the URLSearchParams the person came back with. Returns their profile.
export async function finishSignIn(query, state, verifier) {
  if (!state || query.get('state') !== state || query.get('iss') !== API) {
    throw new Error('This answer does not belong to this sign-in');
  }
  if (query.has('error')) throw new Error(query.get('error'));

  const token = await fetch(`${API}/oauth/token`, {
    method: 'POST',
    body: new URLSearchParams({
      grant_type: 'authorization_code',
      client_id: CLIENT_ID,
      redirect_uri: REDIRECT_URI,
      code: query.get('code'),
      code_verifier: verifier
    })
  });
  if (!token.ok) throw new Error(`No token: ${await token.text()}`);
  const { access_token } = await token.json();

  const profile = await fetch(`${API}/oauth/userinfo`, {
    headers: { Authorization: `Bearer ${access_token}` }
  });
  if (!profile.ok) throw new Error(`No profile: ${await profile.text()}`);
  return profile.json();
}
```

## Garder le profil à jour

Le plus simple est de relire le profil à chaque connexion. Pour le lire entre deux connexions, conservez le jeton de rafraîchissement et échangez-le sur `/oauth/token` avec `grant_type=refresh_token`, `client_id` et `refresh_token`. Chaque échange renvoie un nouveau jeton de rafraîchissement et met fin à l’ancien. Réutiliser un ancien jeton met fin à toute la connexion, car c’est ainsi qu’un jeton volé se trahit.

## Quand une personne retire votre site

Chaque site où une personne s’est connectée reste dans la liste d’Octomind, sous **paramètres → applications et sites web**, même après que vous avez rendu l’accès. La personne peut y retirer le vôtre à tout moment. Vos jetons cessent alors aussitôt de fonctionner.

Nous n’en informons pas votre site, et c’est à vous de fermer la session sur votre site. Donnez donc à vos sessions une date de fin et proposez un moyen de se déconnecter. Si la personne se reconnecte plus tard, `sub` est le même qu’avant.

## Pages de profil publiques

Toute personne qui a un nom d’utilisateur a une page publique à l’adresse `https://octomind.run/@USERNAME`. Vous pouvez y lier le nom d’une personne, par exemple à côté d’un commentaire. Sans nom d’utilisateur, il n’y a pas de page : affichez alors le nom en texte simple.

Les mêmes informations sont ouvertes à tous, sans jeton :

```bash
curl https://api.octomind.run/api/v1/profiles/ada
```

```json
[
  null,
  {
    "username": "ada",
    "name": "Ada Lovelace",
    "bio": "I write programs for machines that do not exist yet.",
    "avatar_url": "https://cdn.example/avatars/picture.webp",
    "joined": "2026-07"
  }
]
```

La première valeur est l’erreur, `null` quand tout s’est bien passé. Un nom d’utilisateur que personne n’a donne 404 avec `e_not_found`. Une adresse IP peut interroger 120 fois par minute, ensuite elle reçoit 429 avec un en-tête `Retry-After`.

La réponse ne contient pas d’identifiant de compte, car un nom d’utilisateur peut passer à une autre personne. Continuez à reconnaître les personnes par `sub`.

## Erreurs

| Où | Réponse | Que faire |
|----|---------|-----------|
| notre page dit qu’il est impossible de connecter cette application | le fichier JSON n’a pas pu être lu, ou `redirect_uri` n’y figure pas | ouvrez vous-même l’adresse du fichier et comparez les valeurs |
| de retour sur votre site | `access_denied` | la personne a refusé ; laissez-la déconnectée |
| de retour sur votre site | `invalid_scope` | demandez uniquement `profile` |
| `/oauth/token` | `invalid_grant` | le code est déjà utilisé, date de plus de 60 secondes, ou le verifier est différent : recommencez |
| `/oauth/userinfo` | 401 `invalid_token` | le jeton a expiré ou la personne a mis fin à l’accès : reconnectez-la |
| `/oauth/userinfo` | 403 `insufficient_scope` | le jeton a été émis pour autre chose que `profile` |

Les bibliothèques qui lisent la configuration des serveurs OAuth trouvent la nôtre à l’adresse `https://api.octomind.run/.well-known/oauth-authorization-server`. Il s’agit d’OAuth, pas d’OpenID Connect : il n’y a pas d’`id_token`, et les scopes `openid` et `email` sont refusés.
