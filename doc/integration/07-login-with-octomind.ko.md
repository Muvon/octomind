# Octomind로 로그인: 사이트에 사용자 로그인시키기

사용자가 이미 가진 Octomind 계정으로 사이트나 앱에 로그인할 수 있게 하세요. 공개 프로필을 받습니다. 영구 ID, 사용자 이름, 이름, 짧은 소개, 사진입니다. 이메일은 절대 받지 않으며, 부여받는 접근 권한으로는 사용자의 에이전트, 대화, 파일, 돈을 열 수 없습니다.

API 키도, 클라이언트 시크릿도, 저희의 승인도 필요 없습니다. 사이트는 작은 JSON 파일 하나로 자신을 설명합니다. 흐름은 PKCE를 사용하는 표준 OAuth 2.1 인가 코드 흐름입니다. 사용자가 저희 페이지에서 동의하고, 일회용 코드를 가지고 여러분의 페이지로 돌아오면, 서버가 그 코드를 프로필과 교환합니다. PKCE는 코드를 요청한 브라우저 방문에 그 코드를 묶어 두는 일회용 비밀값입니다.

## 로그인이 진행되는 방식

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

Octomind 계정이 없는 사람은 도중에 이메일 코드로 무료 계정을 만들 수 있습니다. 사용자 이름이 없는 사람은 동의하기 전에 하나를 정합니다.

## 사이트를 설명하는 파일

사이트의 바뀌지 않는 `https` 주소에 JSON 파일을 두세요. 그 주소가 `client_id`입니다.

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

- `client_id`는 파일 자체의 주소와 정확히 같으며 최대 255자이고, 도메인 뒤에 경로가 있고 포트는 없어야 합니다.
- `client_name`은 사용자가 저희 페이지에서 읽는 이름이며 최대 100자입니다.
- `redirect_uris`에는 사용자를 돌려보낼 수 있는 모든 주소를 최대 10개까지 나열합니다. 글자 하나하나 비교합니다.
- 파일은 공개되어 있고, 최대 10 KB이며, 리디렉션 없이 상태 200으로 응답해야 합니다.

저희는 파일 사본을 한 시간 동안 보관하므로, 변경 사항이 적용되기까지 그만큼 걸릴 수 있습니다.

### 개발하는 동안

컴퓨터에는 공개 `https` 주소가 없으므로, 테스트 앱을 한 번 등록하고 응답에 있는 `client_id`를 사용하세요.

```bash
curl -X POST https://api.octomind.run/oauth/register \
  -H 'Content-Type: application/json' \
  -d '{"client_name":"Example (local)","redirect_uris":["http://localhost:3000/auth/callback"]}'
```

암호화하지 않은 `http`는 `localhost`, `127.0.0.1`, `[::1]`에서만 허용됩니다. 포트는 등록한 것과 달라도 됩니다.

## 1단계: 사용자를 Octomind로 보내기

로그인마다 임의의 값 두 개를 만들고, 이 브라우저만 다시 가져올 수 있는 곳에 보관하세요. 예를 들면 `HttpOnly` 쿠키입니다.

- `state`: 응답이 이번 방문의 것임을 증명합니다.
- `code_verifier`: 43~128자의 영문자, 숫자 또는 `-._~`.

그런 다음 다음 매개변수를 붙여 브라우저를 `https://octomind.run/app/connect`로 리디렉션하세요.

| 매개변수 | 값 |
|----------|----|
| `response_type` | `code` |
| `client_id` | JSON 파일의 주소 |
| `redirect_uri` | `redirect_uris` 중 하나 |
| `scope` | `profile`, 그 외에는 없음 |
| `state` | 만든 임의의 값 |
| `code_challenge` | `code_verifier`의 SHA-256을 `=` 없는 base64url로 표현한 값 |
| `code_challenge_method` | `S256` |

`profile`만 요청하세요. 다른 scope를 넣으면 사용자의 에이전트에 대한 접근 요청이 되고, 저희 페이지는 대신 그에 대해 묻습니다.

## 2단계: 사용자 맞이하기

사용자는 `code`, `state`, `iss`를 가지고 `redirect_uri`로 돌아옵니다. 코드를 사용하기 전에 `state`가 저장해 둔 값인지, `iss`가 `https://api.octomind.run`인지 확인하세요. 사용자가 거부하면 코드 대신 `error=access_denied`를 받습니다.

코드는 60초 안에 교환하세요. 한 번만 쓸 수 있습니다.

```bash
curl -X POST https://api.octomind.run/oauth/token \
  -d grant_type=authorization_code \
  -d client_id=https://example.com/oauth/client.json \
  -d redirect_uri=https://example.com/auth/callback \
  -d code=CODE \
  -d code_verifier=CODE_VERIFIER
```

응답에는 한 시간 동안 유효한 `access_token`과 30일 동안 유효한 `refresh_token`이 있습니다.

## 3단계: 프로필 읽기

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

| 필드 | 의미 |
|------|------|
| `sub` | 계정의 영구 ID입니다. 사용자를 식별할 때는 이것을 쓰세요. |
| `username` | 공개 이름이며 어느 시점에나 고유합니다. 사용자가 바꾸거나 없앨 수 있고, 나중에 다른 사람이 가져갈 수 있습니다. 없으면 `null`입니다. |
| `name` | 표시되기를 원하는 이름, 또는 `null`. |
| `bio` | 사용자에 대한 최대 160자의 글, 또는 빈 문자열. |
| `avatar_url` | 256픽셀 정사각형 WebP 사진, 또는 `null`. |

**절대 `username`으로 사용자를 식별하지 마세요**. 비워진 사용자 이름을 가져간 사람이 여러분의 사이트에서 이전 주인의 계정에 들어가게 됩니다. 이름과 소개는 사람이 쓴 것이므로, HTML에 넣기 전에 이스케이프하세요.

이제 `sub`에 대해 자체 세션을 시작하세요. 프로필이 더 필요 없다면 접근 권한을 돌려주세요.

```bash
curl -X POST https://api.octomind.run/oauth/revoke -d token=REFRESH_TOKEN
```

## JavaScript 예제

Node.js 20, Bun, Deno, Cloudflare Workers처럼 표준 `fetch`와 `crypto`가 있는 모든 서버에서 동작합니다. 두 함수 사이에서 `state`와 `verifier`를 보관하는 방법은 여러분에게 달려 있습니다.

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

## 프로필을 최신으로 유지하기

가장 간단한 방법은 로그인할 때마다 프로필을 다시 읽는 것입니다. 로그인 사이에 읽으려면 리프레시 토큰을 보관했다가 `/oauth/token`에서 `grant_type=refresh_token`, `client_id`, `refresh_token`으로 교환하세요. 교환할 때마다 새 리프레시 토큰이 반환되고 이전 것은 끝납니다. 이전 것을 다시 사용하면 로그인 전체가 끝납니다. 도난당한 토큰은 그렇게 드러나기 때문입니다.

## 사용자가 사이트를 삭제할 때

사용자가 로그인한 모든 웹사이트는 접근 권한을 돌려준 뒤에도 Octomind의 **설정 → 앱과 웹사이트**에 계속 표시됩니다. 사용자는 거기에서 언제든지 여러분의 사이트를 삭제할 수 있습니다. 그러면 여러분의 토큰은 즉시 동작하지 않습니다.

저희는 사이트에 이 사실을 알리지 않으며, 여러분 사이트의 세션은 직접 종료해야 합니다. 그러니 세션에 만료일을 두고 로그아웃할 방법을 제공하세요. 사용자가 나중에 다시 로그인해도 `sub`는 전과 같습니다.

## 공개 프로필 페이지

사용자 이름이 있는 사람은 누구나 `https://octomind.run/@USERNAME`에 공개 페이지가 있습니다. 예를 들어 댓글 옆에서 사람의 이름을 이 페이지에 연결할 수 있습니다. 사용자 이름이 없으면 페이지도 없으므로 이름을 일반 텍스트로 표시하세요.

같은 정보는 토큰 없이 누구나 볼 수 있습니다.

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

첫 번째 값은 오류이며, 문제가 없으면 `null`입니다. 아무도 쓰지 않는 사용자 이름은 `e_not_found`와 함께 404를 반환합니다. IP 주소 하나는 1분에 120번 요청할 수 있고, 그 이상이면 `Retry-After` 헤더와 함께 429를 받습니다.

사용자 이름은 다른 사람에게 넘어갈 수 있으므로 응답에는 계정 ID가 없습니다. 사용자는 계속 `sub`로 식별하세요.

## 오류

| 위치 | 응답 | 할 일 |
|------|------|-------|
| 저희 페이지에 "이 앱은 연결할 수 없어요"라고 표시됨 | JSON 파일을 읽을 수 없거나, `redirect_uri`가 그 안에 없음 | 파일 주소를 직접 열어 값을 비교하세요 |
| 사이트로 돌아왔을 때 | `access_denied` | 사용자가 거부했습니다. 로그아웃 상태로 두세요 |
| 사이트로 돌아왔을 때 | `invalid_scope` | `profile`만 요청하세요 |
| `/oauth/token` | `invalid_grant` | 코드가 이미 사용되었거나, 60초가 지났거나, verifier가 다릅니다. 처음부터 다시 하세요 |
| `/oauth/userinfo` | 401 `invalid_token` | 토큰이 만료되었거나 사용자가 접근을 끝냈습니다. 다시 로그인시키세요 |
| `/oauth/userinfo` | 403 `insufficient_scope` | 토큰이 `profile`이 아닌 용도로 발급되었습니다 |

OAuth 서버 설정을 읽는 라이브러리는 `https://api.octomind.run/.well-known/oauth-authorization-server`에서 저희 설정을 찾습니다. 이것은 OpenID Connect가 아니라 OAuth입니다. `id_token`은 없으며, `openid`와 `email` scope는 거부됩니다.
