# Login with Octomind: Sign People In to Your Site

Let people sign in to your site or app with the Octomind account they already have. You get their public profile, and
never their email. The profile is a permanent id, username, name, short description and picture. The access you receive
cannot open their agents, conversations, files or money.

You do not need an API key, a client secret or our approval. Your site describes itself in one small JSON file. The flow
is the standard OAuth 2.1 authorization code flow with PKCE: the person agrees on our page, comes back to yours with a
one-time code, and your server trades the code for the profile. PKCE is a one-time secret that ties the code to the
browser visit that asked for it.

## How a sign-in runs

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

A person without an Octomind account can make one on the way, for free, with an email code. A person without a username
picks one before they agree.

## The file that describes your site

Put a JSON file on your site, at an `https` address that does not change. That address is your `client_id`.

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

- `client_id` is exactly the address of the file itself, at most 255 characters, with a path after the domain and no
  port.
- `client_name` is what the person reads on our page, at most 100 characters.
- `redirect_uris` lists every address we may send the person back to, at most 10. They are compared character by
  character.
- The file is public, at most 10 KB, and answers with status 200 without a redirect.

We keep a copy of the file for an hour, so a change can take that long to work.

### While you develop

Your computer has no public `https` address, so register a test app once and use the `client_id` in the answer:

```bash
curl -X POST https://api.octomind.run/oauth/register \
  -H 'Content-Type: application/json' \
  -d '{"client_name":"Example (local)","redirect_uris":["http://localhost:3000/auth/callback"]}'
```

Plain `http` is accepted only for `localhost`, `127.0.0.1` and `[::1]`. The port may differ from the registered one.

## Step 1: send the person to Octomind

Make two random values for each sign-in, and keep them where only this browser can bring them back, for example in an
`HttpOnly` cookie:

- `state`, which proves that the answer belongs to this visit;
- `code_verifier`, 43 to 128 letters, digits or `-._~`.

Then redirect the browser to `https://octomind.run/app/connect` with these parameters:

| Parameter | Value |
|-----------|-------|
| `response_type` | `code` |
| `client_id` | the address of your JSON file |
| `redirect_uri` | one of your `redirect_uris` |
| `scope` | `profile`, and nothing else |
| `state` | your random value |
| `code_challenge` | the SHA-256 of `code_verifier`, in base64url without `=` |
| `code_challenge_method` | `S256` |

Ask for `profile` alone. Any other scope makes the request one for access to the person's agents, and our page then asks
them about that instead.

## Step 2: take the person back

They return to your `redirect_uri` with `code`, `state` and `iss`. Before you use the code, check that `state` is the
value you stored and that `iss` is `https://api.octomind.run`. If the person said no, you get `error=access_denied`
instead of a code.

Trade the code within 60 seconds. It works once:

```bash
curl -X POST https://api.octomind.run/oauth/token \
  -d grant_type=authorization_code \
  -d client_id=https://example.com/oauth/client.json \
  -d redirect_uri=https://example.com/auth/callback \
  -d code=CODE \
  -d code_verifier=CODE_VERIFIER
```

The answer has an `access_token` that works for one hour and a `refresh_token` that works for 30 days.

## Step 3: read the profile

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

| Field | Meaning |
|-------|---------|
| `sub` | The permanent id of the account. Use this one to recognize the person. |
| `username` | Their public name, unique at any moment. They can change or remove it, and somebody else can take it later. `null` when there is none. |
| `name` | The name they want shown, or `null`. |
| `bio` | Up to 160 characters about them, or an empty string. |
| `avatar_url` | A square 256-pixel WebP picture, or `null`. |

**Never recognize a person by `username`.** Whoever takes a freed username would get into the old owner's account on your
site. Names and descriptions are written by people, so escape them before you put them into HTML.

Now start your own session for `sub`. If you do not need the profile again, give the access back:

```bash
curl -X POST https://api.octomind.run/oauth/revoke -d token=REFRESH_TOKEN
```

## Example in JavaScript

It runs on any server with the standard `fetch` and `crypto`, such as Node.js 20, Bun, Deno or Cloudflare Workers.
Storing `state` and `verifier` between the two functions is up to you.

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

## Keeping the profile fresh

The simplest way is to read the profile again at each sign-in. To read it between sign-ins, keep the refresh token and
trade it at `/oauth/token` with `grant_type=refresh_token`, `client_id` and `refresh_token`. Each trade returns a new
refresh token and ends the old one. Using an old one again ends the whole sign-in, because that is how a stolen token
shows itself.

## When a person removes your site

Every website a person signed in to stays listed in Octomind under **settings → apps & websites**, also after you gave
the access back. They can remove yours there at any time. Your tokens then stop working at once.

We do not tell your site about it, and the session on your site is yours to end. So give your sessions an end date and
offer a way to sign out. If the person signs in again later, `sub` is the same as before.

## Public profile pages

Everyone with a username has a public page at `https://octomind.run/@USERNAME`. You can link a person's name to it, for
example next to a comment. Without a username there is no page, so show the name as plain text.

The same information is open to everyone, without a token:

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

The first value is the error, `null` when all went well. A username nobody has gives 404 with `e_not_found`. One IP
address can ask 120 times a minute, then it gets 429 with a `Retry-After` header.

The answer has no account id, because a username can move to another person. Keep recognizing people by `sub`.

## Errors

| Where | Answer | What to do |
|-------|--------|------------|
| our page says the app can't be connected | the JSON file could not be read, or `redirect_uri` is not in it | open the file's address yourself and compare the values |
| back at your site | `access_denied` | the person said no; let them stay signed out |
| back at your site | `invalid_scope` | ask for `profile` only |
| `/oauth/token` | `invalid_grant` | the code is used, older than 60 seconds, or the verifier is another one: start again |
| `/oauth/userinfo` | 401 `invalid_token` | the token expired or the person ended the access: sign in again |
| `/oauth/userinfo` | 403 `insufficient_scope` | the token was issued for something other than `profile` |

Libraries that read OAuth server settings find ours at
`https://api.octomind.run/.well-known/oauth-authorization-server`. This is OAuth, not OpenID Connect: there is no
`id_token`, and the scopes `openid` and `email` are refused.
