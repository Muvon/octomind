# Entrar com o Octomind: faça as pessoas entrarem no seu site

Deixe as pessoas entrarem no seu site ou app com a conta do Octomind que já têm. Você recebe o perfil público delas,
mas nunca o e-mail. O perfil é um id permanente, nome de usuário, nome, descrição curta e foto. O acesso que você recebe não
consegue abrir os agentes, as conversas, os arquivos nem o dinheiro delas.

Você não precisa de chave de API, de segredo de cliente nem da nossa aprovação. Seu site se descreve em um pequeno arquivo
JSON. O fluxo é o fluxo padrão de código de autorização do OAuth 2.1 com PKCE: a pessoa concorda na nossa página, volta para
a sua com um código de uso único, e seu servidor troca o código pelo perfil. O PKCE é um segredo de uso único que prende o
código à visita do navegador que o pediu.

## Como um login acontece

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

Quem não tem conta no Octomind pode criar uma no caminho, de graça, com um código por e-mail. Quem não tem nome de usuário
escolhe um antes de concordar.

## O arquivo que descreve seu site

Coloque um arquivo JSON no seu site, em um endereço `https` que não muda. Esse endereço é o seu `client_id`.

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

- `client_id` é exatamente o endereço do próprio arquivo, com no máximo 255 caracteres, com um caminho depois do domínio e
  sem porta.
- `client_name` é o que a pessoa lê na nossa página, com no máximo 100 caracteres.
- `redirect_uris` lista todos os endereços para os quais podemos mandar a pessoa de volta, no máximo 10. Eles são comparados
  caractere por caractere.
- O arquivo é público, tem no máximo 10 KB e responde com status 200 sem redirecionamento.

Guardamos uma cópia do arquivo por uma hora, então uma mudança pode levar esse tempo para funcionar.

### Enquanto você desenvolve

Seu computador não tem um endereço `https` público, então registre um app de teste uma vez e use o `client_id` da resposta:

```bash
curl -X POST https://api.octomind.run/oauth/register \
  -H 'Content-Type: application/json' \
  -d '{"client_name":"Example (local)","redirect_uris":["http://localhost:3000/auth/callback"]}'
```

O `http` sem criptografia é aceito apenas para `localhost`, `127.0.0.1` e `[::1]`. A porta pode ser diferente da registrada.

## Passo 1: envie a pessoa para o Octomind

Gere dois valores aleatórios para cada login e guarde-os onde só este navegador possa trazê-los de volta, por exemplo em um
cookie `HttpOnly`:

- `state`, que prova que a resposta pertence a esta visita;
- `code_verifier`, de 43 a 128 letras, dígitos ou `-._~`.

Depois redirecione o navegador para `https://octomind.run/app/connect` com estes parâmetros:

| Parâmetro | Valor |
|-----------|-------|
| `response_type` | `code` |
| `client_id` | o endereço do seu arquivo JSON |
| `redirect_uri` | uma das suas `redirect_uris` |
| `scope` | `profile`, e nada mais |
| `state` | seu valor aleatório |
| `code_challenge` | o SHA-256 do `code_verifier`, em base64url sem `=` |
| `code_challenge_method` | `S256` |

Peça apenas `profile`. Qualquer outro scope transforma o pedido em um pedido de acesso aos agentes da pessoa, e aí a nossa
página pergunta a ela sobre isso.

## Passo 2: receba a pessoa de volta

Ela volta para a sua `redirect_uri` com `code`, `state` e `iss`. Antes de usar o código, confira que `state` é o valor que
você guardou e que `iss` é `https://api.octomind.run`. Se a pessoa recusou, você recebe `error=access_denied` em vez de um
código.

Troque o código em até 60 segundos. Ele funciona uma única vez:

```bash
curl -X POST https://api.octomind.run/oauth/token \
  -d grant_type=authorization_code \
  -d client_id=https://example.com/oauth/client.json \
  -d redirect_uri=https://example.com/auth/callback \
  -d code=CODE \
  -d code_verifier=CODE_VERIFIER
```

A resposta traz um `access_token` que funciona por uma hora e um `refresh_token` que funciona por 30 dias.

## Passo 3: leia o perfil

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
| `sub` | O id permanente da conta. Use este para reconhecer a pessoa. |
| `username` | O nome público dela, único a cada momento. Ela pode mudá-lo ou removê-lo, e outra pessoa pode pegá-lo depois. `null` quando não há nenhum. |
| `name` | O nome que ela quer que apareça, ou `null`. |
| `bio` | Até 160 caracteres sobre ela, ou uma string vazia. |
| `avatar_url` | Uma foto WebP quadrada de 256 pixels, ou `null`. |

**Nunca reconheça uma pessoa pelo `username`.** Quem pegar um nome de usuário liberado entraria na conta do antigo dono no
seu site. Nomes e descrições são escritos por pessoas, então escape-os antes de colocá-los em HTML.

Agora inicie a sua própria sessão para `sub`. Se você não precisar do perfil de novo, devolva o acesso:

```bash
curl -X POST https://api.octomind.run/oauth/revoke -d token=REFRESH_TOKEN
```

## Exemplo em JavaScript

Ele roda em qualquer servidor com `fetch` e `crypto` padrão, como Node.js 20, Bun, Deno ou Cloudflare Workers. Guardar
`state` e `verifier` entre as duas funções fica por sua conta.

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

## Manter o perfil atualizado

O jeito mais simples é ler o perfil de novo a cada login. Para lê-lo entre logins, guarde o token de atualização e troque-o
em `/oauth/token` com `grant_type=refresh_token`, `client_id` e `refresh_token`. Cada troca devolve um novo token de
atualização e encerra o antigo. Usar um antigo de novo encerra o login inteiro, porque é assim que um token roubado se
revela.

## Quando a pessoa remove o seu site

Todo site em que a pessoa fez login continua listado no Octomind, em **configurações → apps e sites**, mesmo depois que
você devolveu o acesso. Ela pode remover o seu ali a qualquer momento. A partir daí os seus tokens param de funcionar na
hora.

Não avisamos o seu site, e a sessão no seu site cabe a você encerrar. Por isso, dê uma data de fim às suas sessões e
ofereça um jeito de sair. Se a pessoa fizer login de novo mais tarde, o `sub` é o mesmo de antes.

## Páginas públicas de perfil

Todo mundo que tem nome de usuário tem uma página pública em `https://octomind.run/@USERNAME`. Você pode ligar o nome de
uma pessoa a ela, por exemplo ao lado de um comentário. Sem nome de usuário não há página, então mostre o nome como
texto simples.

As mesmas informações são abertas a todos, sem token:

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

O primeiro valor é o erro, `null` quando deu tudo certo. Um nome de usuário que ninguém tem dá 404 com `e_not_found`.
Um endereço IP pode consultar 120 vezes por minuto, depois recebe 429 com um cabeçalho `Retry-After`.

A resposta não tem o id da conta, porque um nome de usuário pode passar para outra pessoa. Continue reconhecendo as
pessoas pelo `sub`.

## Erros

| Onde | Resposta | O que fazer |
|------|----------|-------------|
| nossa página diz que não é possível conectar este app | o arquivo JSON não pôde ser lido, ou `redirect_uri` não está nele | abra você o endereço do arquivo e compare os valores |
| de volta ao seu site | `access_denied` | a pessoa recusou; deixe-a sem login |
| de volta ao seu site | `invalid_scope` | peça apenas `profile` |
| `/oauth/token` | `invalid_grant` | o código já foi usado, tem mais de 60 segundos ou o verifier é outro: comece de novo |
| `/oauth/userinfo` | 401 `invalid_token` | o token expirou ou a pessoa encerrou o acesso: faça o login de novo |
| `/oauth/userinfo` | 403 `insufficient_scope` | o token foi emitido para algo diferente de `profile` |

Bibliotecas que leem as configurações de servidores OAuth encontram as nossas em
`https://api.octomind.run/.well-known/oauth-authorization-server`. Isto é OAuth, não OpenID Connect: não há `id_token`, e os
scopes `openid` e `email` são recusados.
