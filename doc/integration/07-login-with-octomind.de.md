# Anmelden mit Octomind: Melde Leute auf deiner Website an

Lass Leute sich auf deiner Website oder in deiner App mit ihrem Octomind-Konto anmelden. Du bekommst ihr öffentliches
Profil, aber nie ihre E-Mail-Adresse. Das Profil besteht aus einer dauerhaften ID, Benutzername, Name, Kurzbeschreibung und
Bild. Der Zugriff, den du erhältst, kann weder ihre Agents noch ihre Gespräche, Dateien oder ihr Geld öffnen.

Du brauchst keinen API-Schlüssel, kein Client-Secret und keine Freigabe von uns. Deine Website beschreibt sich in einer
kleinen JSON-Datei. Der Ablauf ist der übliche Authorization-Code-Ablauf von OAuth 2.1 mit PKCE: Die Person stimmt auf
unserer Seite zu, kommt mit einem Einmalcode auf deine zurück, und dein Server tauscht den Code gegen das Profil. PKCE ist
ein Einmalgeheimnis, das den Code an den Browserbesuch bindet, der ihn angefordert hat.

## Wie eine Anmeldung abläuft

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

Wer noch kein Octomind-Konto hat, kann unterwegs kostenlos eines anlegen, mit einem Code per E-Mail. Wer keinen Benutzernamen
hat, wählt einen, bevor er zustimmt.

## Die Datei, die deine Website beschreibt

Lege eine JSON-Datei auf deiner Website ab, unter einer `https`-Adresse, die sich nicht ändert. Diese Adresse ist deine
`client_id`.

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

- `client_id` ist genau die Adresse der Datei selbst, höchstens 255 Zeichen, mit einem Pfad nach der Domain und ohne Port.
- `client_name` ist das, was die Person auf unserer Seite liest, höchstens 100 Zeichen.
- `redirect_uris` listet alle Adressen auf, an die wir die Person zurückschicken dürfen, höchstens 10. Sie werden Zeichen für
  Zeichen verglichen.
- Die Datei ist öffentlich, höchstens 10 KB groß und antwortet mit Status 200 ohne Weiterleitung.

Wir behalten eine Kopie der Datei eine Stunde lang, eine Änderung kann also so lange brauchen, bis sie wirkt.

### Während du entwickelst

Dein Rechner hat keine öffentliche `https`-Adresse. Registriere deshalb einmal eine Test-App und verwende die `client_id` aus
der Antwort:

```bash
curl -X POST https://api.octomind.run/oauth/register \
  -H 'Content-Type: application/json' \
  -d '{"client_name":"Example (local)","redirect_uris":["http://localhost:3000/auth/callback"]}'
```

Reines `http` wird nur für `localhost`, `127.0.0.1` und `[::1]` akzeptiert. Der Port darf vom registrierten abweichen.

## Schritt 1: Schicke die Person zu Octomind

Erzeuge für jede Anmeldung zwei Zufallswerte und bewahre sie dort auf, von wo nur dieser Browser sie zurückbringen kann, zum
Beispiel in einem `HttpOnly`-Cookie:

- `state`, das beweist, dass die Antwort zu diesem Besuch gehört;
- `code_verifier`, 43 bis 128 Buchstaben, Ziffern oder `-._~`.

Leite dann den Browser mit diesen Parametern auf `https://octomind.run/app/connect` weiter:

| Parameter | Wert |
|-----------|------|
| `response_type` | `code` |
| `client_id` | die Adresse deiner JSON-Datei |
| `redirect_uri` | eine deiner `redirect_uris` |
| `scope` | `profile` und nichts anderes |
| `state` | dein Zufallswert |
| `code_challenge` | der SHA-256-Hash von `code_verifier`, in base64url ohne `=` |
| `code_challenge_method` | `S256` |

Fordere nur `profile` an. Jeder andere Scope macht daraus eine Anfrage nach Zugriff auf die Agents der Person, und unsere
Seite fragt sie dann stattdessen danach.

## Schritt 2: Nimm die Person wieder in Empfang

Sie kommt mit `code`, `state` und `iss` zu deiner `redirect_uri` zurück. Bevor du den Code verwendest, prüfe, dass `state`
der Wert ist, den du gespeichert hast, und dass `iss` `https://api.octomind.run` ist. Hat die Person abgelehnt, bekommst du
statt eines Codes `error=access_denied`.

Tausche den Code innerhalb von 60 Sekunden ein. Er funktioniert nur einmal:

```bash
curl -X POST https://api.octomind.run/oauth/token \
  -d grant_type=authorization_code \
  -d client_id=https://example.com/oauth/client.json \
  -d redirect_uri=https://example.com/auth/callback \
  -d code=CODE \
  -d code_verifier=CODE_VERIFIER
```

Die Antwort enthält ein `access_token`, das eine Stunde lang gilt, und ein `refresh_token`, das 30 Tage lang gilt.

## Schritt 3: Lies das Profil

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

| Feld | Bedeutung |
|------|-----------|
| `sub` | Die dauerhafte ID des Kontos. Daran erkennst du die Person wieder. |
| `username` | Ihr öffentlicher Name, zu jedem Zeitpunkt eindeutig. Sie kann ihn ändern oder entfernen, und jemand anderes kann ihn später übernehmen. `null`, wenn es keinen gibt. |
| `name` | Der Name, der angezeigt werden soll, oder `null`. |
| `bio` | Bis zu 160 Zeichen über die Person, oder eine leere Zeichenkette. |
| `avatar_url` | Ein quadratisches WebP-Bild mit 256 Pixeln, oder `null`. |

**Erkenne eine Person nie an `username`.** Wer einen frei gewordenen Benutzernamen übernimmt, käme auf deiner Website in das
Konto des früheren Inhabers. Namen und Beschreibungen werden von Menschen geschrieben, also maskiere sie, bevor du sie in
HTML einsetzt.

Starte jetzt deine eigene Sitzung für `sub`. Wenn du das Profil nicht noch einmal brauchst, gib den Zugriff zurück:

```bash
curl -X POST https://api.octomind.run/oauth/revoke -d token=REFRESH_TOKEN
```

## Beispiel in JavaScript

Es läuft auf jedem Server mit dem standardmäßigen `fetch` und `crypto`, etwa mit Node.js 20, Bun, Deno oder Cloudflare
Workers. Wie du `state` und `verifier` zwischen den beiden Funktionen aufbewahrst, bleibt dir überlassen.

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

## Das Profil aktuell halten

Am einfachsten liest du das Profil bei jeder Anmeldung erneut. Um es zwischen den Anmeldungen zu lesen, bewahre das
Refresh-Token auf und tausche es unter `/oauth/token` mit `grant_type=refresh_token`, `client_id` und `refresh_token` ein.
Jeder Tausch liefert ein neues Refresh-Token und macht das alte ungültig. Wird ein altes noch einmal verwendet, endet die
gesamte Anmeldung, denn so verrät sich ein gestohlenes Token.

## Wenn jemand deine Website entfernt

Jede Website, auf der sich eine Person angemeldet hat, bleibt in Octomind unter **Einstellungen → Apps & Websites**
aufgelistet, auch nachdem du den Zugriff zurückgegeben hast. Die Person kann deine dort jederzeit entfernen. Deine Tokens
funktionieren dann sofort nicht mehr.

Wir sagen deiner Website nichts davon, und die Sitzung auf deiner Website musst du selbst beenden. Gib deinen Sitzungen
also ein Ablaufdatum und biete eine Abmeldung an. Meldet sich die Person später wieder an, ist `sub` dasselbe wie vorher.

## Öffentliche Profilseiten

Wer einen Benutzernamen hat, hat eine öffentliche Seite unter `https://octomind.run/@USERNAME`. Du kannst den Namen
einer Person damit verlinken, zum Beispiel neben einem Kommentar. Ohne Benutzernamen gibt es keine Seite, zeige den
Namen dann als reinen Text.

Dieselben Angaben sind für alle offen, ohne Token:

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

Der erste Wert ist der Fehler, `null`, wenn alles geklappt hat. Ein Benutzername, den niemand hat, ergibt 404 mit
`e_not_found`. Eine IP-Adresse kann 120-mal pro Minute anfragen, danach bekommt sie 429 mit einem
`Retry-After`-Header.

Die Antwort enthält keine Konto-ID, weil ein Benutzername auf eine andere Person übergehen kann. Erkenne Personen
weiterhin an `sub`.

## Fehler

| Wo | Antwort | Was zu tun ist |
|----|---------|----------------|
| unsere Seite sagt, diese App kann nicht verbunden werden | die JSON-Datei konnte nicht gelesen werden, oder `redirect_uri` steht nicht darin | öffne die Adresse der Datei selbst und vergleiche die Werte |
| zurück auf deiner Website | `access_denied` | die Person hat abgelehnt; lass sie abgemeldet |
| zurück auf deiner Website | `invalid_scope` | fordere nur `profile` an |
| `/oauth/token` | `invalid_grant` | der Code wurde schon verwendet, ist älter als 60 Sekunden, oder der Verifier ist ein anderer: fang von vorn an |
| `/oauth/userinfo` | 401 `invalid_token` | das Token ist abgelaufen oder die Person hat den Zugriff beendet: melde sie erneut an |
| `/oauth/userinfo` | 403 `insufficient_scope` | das Token wurde für etwas anderes als `profile` ausgestellt |

Bibliotheken, die OAuth-Servereinstellungen lesen, finden unsere unter
`https://api.octomind.run/.well-known/oauth-authorization-server`. Das ist OAuth, nicht OpenID Connect: Es gibt kein
`id_token`, und die Scopes `openid` und `email` werden abgelehnt.
