# Iniciar sesión con Octomind: identifica a la gente en tu sitio

Deja que la gente inicie sesión en tu sitio o app con la cuenta de Octomind que ya tiene. Obtienes su perfil público, pero
nunca su correo. El perfil es un id permanente, nombre de usuario, nombre, descripción corta y foto. El acceso que recibes
no puede abrir sus agentes, conversaciones, archivos ni dinero.

No necesitas una clave de API, un secreto de cliente ni nuestra aprobación. Tu sitio se describe a sí mismo en un pequeño
archivo JSON. El flujo es el flujo estándar de código de autorización de OAuth 2.1 con PKCE: la persona acepta en nuestra
página, vuelve a la tuya con un código de un solo uso, y tu servidor cambia el código por el perfil. PKCE es un secreto de un
solo uso que ata el código a la visita del navegador que lo pidió.

## Cómo transcurre un inicio de sesión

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

Quien no tiene cuenta de Octomind puede crearla por el camino, gratis, con un código por correo. Quien no tiene nombre de
usuario elige uno antes de aceptar.

## El archivo que describe tu sitio

Pon un archivo JSON en tu sitio, en una dirección `https` que no cambie. Esa dirección es tu `client_id`.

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

- `client_id` es exactamente la dirección del propio archivo, de 255 caracteres como máximo, con una ruta después del dominio
  y sin puerto.
- `client_name` es lo que la persona lee en nuestra página, de 100 caracteres como máximo.
- `redirect_uris` enumera todas las direcciones a las que podemos devolver a la persona, 10 como máximo. Se comparan carácter
  por carácter.
- El archivo es público, de 10 KB como máximo, y responde con estado 200 sin redirección.

Guardamos una copia del archivo durante una hora, así que un cambio puede tardar ese tiempo en funcionar.

### Mientras desarrollas

Tu ordenador no tiene una dirección `https` pública, así que registra una app de prueba una vez y usa el `client_id` de la
respuesta:

```bash
curl -X POST https://api.octomind.run/oauth/register \
  -H 'Content-Type: application/json' \
  -d '{"client_name":"Example (local)","redirect_uris":["http://localhost:3000/auth/callback"]}'
```

El `http` sin cifrar solo se acepta para `localhost`, `127.0.0.1` y `[::1]`. El puerto puede ser distinto del registrado.

## Paso 1: envía a la persona a Octomind

Genera dos valores aleatorios para cada inicio de sesión y guárdalos donde solo este navegador pueda traerlos de vuelta, por
ejemplo en una cookie `HttpOnly`:

- `state`, que demuestra que la respuesta pertenece a esta visita;
- `code_verifier`, de 43 a 128 letras, dígitos o `-._~`.

Después redirige el navegador a `https://octomind.run/app/connect` con estos parámetros:

| Parámetro | Valor |
|-----------|-------|
| `response_type` | `code` |
| `client_id` | la dirección de tu archivo JSON |
| `redirect_uri` | una de tus `redirect_uris` |
| `scope` | `profile`, y nada más |
| `state` | tu valor aleatorio |
| `code_challenge` | el SHA-256 de `code_verifier`, en base64url sin `=` |
| `code_challenge_method` | `S256` |

Pide solo `profile`. Cualquier otro scope convierte la solicitud en una de acceso a los agentes de la persona, y entonces
nuestra página le pregunta por eso.

## Paso 2: recibe de vuelta a la persona

Vuelve a tu `redirect_uri` con `code`, `state` e `iss`. Antes de usar el código, comprueba que `state` es el valor que
guardaste y que `iss` es `https://api.octomind.run`. Si la persona dijo que no, recibes `error=access_denied` en lugar de un
código.

Cambia el código antes de 60 segundos. Funciona una sola vez:

```bash
curl -X POST https://api.octomind.run/oauth/token \
  -d grant_type=authorization_code \
  -d client_id=https://example.com/oauth/client.json \
  -d redirect_uri=https://example.com/auth/callback \
  -d code=CODE \
  -d code_verifier=CODE_VERIFIER
```

La respuesta trae un `access_token` que funciona durante una hora y un `refresh_token` que funciona durante 30 días.

## Paso 3: lee el perfil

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

| Campo | Significado |
|-------|-------------|
| `sub` | El id permanente de la cuenta. Usa este para reconocer a la persona. |
| `username` | Su nombre público, único en cada momento. Puede cambiarlo o quitarlo, y otra persona puede quedárselo después. `null` cuando no hay ninguno. |
| `name` | El nombre que quiere que se muestre, o `null`. |
| `bio` | Hasta 160 caracteres sobre la persona, o una cadena vacía. |
| `avatar_url` | Una foto WebP cuadrada de 256 píxeles, o `null`. |

**Nunca reconozcas a una persona por `username`.** Quien se quede con un nombre de usuario liberado entraría en la cuenta del
antiguo dueño en tu sitio. Los nombres y las descripciones los escriben personas, así que escápalos antes de ponerlos en
HTML.

Ahora inicia tu propia sesión para `sub`. Si no vas a necesitar el perfil otra vez, devuelve el acceso:

```bash
curl -X POST https://api.octomind.run/oauth/revoke -d token=REFRESH_TOKEN
```

## Ejemplo en JavaScript

Funciona en cualquier servidor con `fetch` y `crypto` estándar, como Node.js 20, Bun, Deno o Cloudflare Workers. Cómo guardar
`state` y `verifier` entre las dos funciones es cosa tuya.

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

## Mantener el perfil al día

Lo más sencillo es volver a leer el perfil en cada inicio de sesión. Para leerlo entre inicios de sesión, guarda el token de
actualización y cámbialo en `/oauth/token` con `grant_type=refresh_token`, `client_id` y `refresh_token`. Cada cambio
devuelve un token de actualización nuevo y anula el anterior. Volver a usar uno anterior termina todo el inicio de sesión,
porque así se delata un token robado.

## Cuando una persona quita tu sitio

Cada sitio en el que una persona inició sesión sigue en la lista de Octomind, en **ajustes → apps y sitios web**, también
después de que hayas devuelto el acceso. Puede quitar el tuyo ahí en cualquier momento. Entonces tus tokens dejan de
funcionar al instante.

No avisamos a tu sitio, y la sesión en tu sitio te toca cerrarla a ti. Así que ponles a tus sesiones una fecha de
caducidad y ofrece una forma de cerrar sesión. Si la persona vuelve a iniciar sesión más tarde, `sub` es el mismo de antes.

## Páginas de perfil públicas

Todo el que tiene nombre de usuario tiene una página pública en `https://octomind.run/@USERNAME`. Puedes enlazar a ella
el nombre de una persona, por ejemplo junto a un comentario. Sin nombre de usuario no hay página, así que muestra el
nombre como texto sin enlace.

La misma información está abierta a todos, sin token:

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

El primer valor es el error, `null` cuando todo ha ido bien. Un nombre de usuario que nadie tiene da 404 con
`e_not_found`. Una dirección IP puede preguntar 120 veces por minuto, después recibe 429 con una cabecera
`Retry-After`.

La respuesta no lleva el id de la cuenta, porque un nombre de usuario puede pasar a otra persona. Sigue reconociendo a
las personas por `sub`.

## Errores

| Dónde | Respuesta | Qué hacer |
|-------|-----------|-----------|
| nuestra página dice que no se puede conectar esta app | no se pudo leer el archivo JSON, o `redirect_uri` no está en él | abre tú la dirección del archivo y compara los valores |
| de vuelta en tu sitio | `access_denied` | la persona dijo que no; deja que siga sin iniciar sesión |
| de vuelta en tu sitio | `invalid_scope` | pide solo `profile` |
| `/oauth/token` | `invalid_grant` | el código ya se usó, tiene más de 60 segundos o el verifier es otro: empieza de nuevo |
| `/oauth/userinfo` | 401 `invalid_token` | el token caducó o la persona puso fin al acceso: vuelve a iniciar sesión |
| `/oauth/userinfo` | 403 `insufficient_scope` | el token se emitió para algo distinto de `profile` |

Las bibliotecas que leen la configuración de un servidor OAuth encuentran la nuestra en
`https://api.octomind.run/.well-known/oauth-authorization-server`. Esto es OAuth, no OpenID Connect: no hay `id_token`, y los
scopes `openid` y `email` se rechazan.
