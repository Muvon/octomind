# 使用 Octomind 登入：讓使用者登入你的網站

讓大家用已有的 Octomind 帳戶登入你的網站或應用程式。你會取得他們的公開資料：永久 ID、使用者名稱、姓名、簡短介紹和頭像。你永遠拿不到他們的電子郵件，
你取得的存取權也無法開啟他們的代理程式、對話、檔案或金錢。

你不需要 API 金鑰、用戶端密鑰，也不需要我們的核准。你的網站用一個小小的 JSON 檔案描述自己。
整個流程是搭配 PKCE 的標準 OAuth 2.1 授權碼流程：使用者在我們的頁面上同意，帶著一次性代碼回到你的頁面，你的伺服器用代碼換取資料。
PKCE 是一個一次性密鑰，把代碼和請求它的那次瀏覽器造訪綁在一起。

## 登入的過程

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

沒有 Octomind 帳戶的人可以在途中用電子郵件驗證碼免費建立一個。沒有使用者名稱的人要在同意之前先選一個。

## 描述你網站的檔案

在你的網站上放一個 JSON 檔案，位於一個不會改變的 `https` 網址。這個網址就是你的 `client_id`。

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

- `client_id` 就是這個檔案本身的網址，最多 255 個字元，網域後面要有路徑，且不含連接埠。
- `client_name` 是使用者在我們頁面上看到的內容，最多 100 個字元。
- `redirect_uris` 列出我們可以把使用者送回的所有網址，最多 10 個。它們會逐字元比對。
- 檔案是公開的，最大 10 KB，並以狀態碼 200 回應，不做重新導向。

我們會把檔案的副本保留一小時，所以變更可能要這麼久才會生效。

### 開發期間

你的電腦沒有公開的 `https` 網址，因此請註冊一次測試應用程式，並使用回應中的 `client_id`：

```bash
curl -X POST https://api.octomind.run/oauth/register \
  -H 'Content-Type: application/json' \
  -d '{"client_name":"Example (local)","redirect_uris":["http://localhost:3000/auth/callback"]}'
```

只有 `localhost`、`127.0.0.1` 和 `[::1]` 接受未加密的 `http`。連接埠可以和註冊時的不同。

## 第 1 步：把使用者送到 Octomind

每次登入都產生兩個隨機值，並把它們存放在只有這個瀏覽器能帶回來的地方，例如 `HttpOnly` cookie 中：

- `state`，用來證明回應屬於這次造訪；
- `code_verifier`，由 43 到 128 個字母、數字或 `-._~` 組成。

接著帶上以下參數，把瀏覽器重新導向到 `https://octomind.run/app/connect`：

| 參數 | 值 |
|------|----|
| `response_type` | `code` |
| `client_id` | 你的 JSON 檔案的網址 |
| `redirect_uri` | 你的 `redirect_uris` 之一 |
| `scope` | `profile`，而且僅此一項 |
| `state` | 你的隨機值 |
| `code_challenge` | `code_verifier` 的 SHA-256，以不含 `=` 的 base64url 表示 |
| `code_challenge_method` | `S256` |

只要求 `profile`。任何其他 scope 都會讓請求變成存取使用者代理程式的請求，我們的頁面就會改為向使用者詢問這件事。

## 第 2 步：接回使用者

使用者帶著 `code`、`state` 和 `iss` 回到你的 `redirect_uri`。使用代碼之前，請確認 `state` 是你儲存的值，
且 `iss` 是 `https://api.octomind.run`。如果使用者拒絕了，你收到的不是代碼，而是 `error=access_denied`。

請在 60 秒內兌換代碼。它只能使用一次：

```bash
curl -X POST https://api.octomind.run/oauth/token \
  -d grant_type=authorization_code \
  -d client_id=https://example.com/oauth/client.json \
  -d redirect_uri=https://example.com/auth/callback \
  -d code=CODE \
  -d code_verifier=CODE_VERIFIER
```

回應中包含有效期一小時的 `access_token` 和有效期 30 天的 `refresh_token`。

## 第 3 步：讀取資料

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

| 欄位 | 意義 |
|------|------|
| `sub` | 帳戶的永久 ID。用它來辨認使用者。 |
| `username` | 使用者的公開名稱，任何時刻都是唯一的。使用者可以變更或移除它，之後別人也可以使用它。沒有時為 `null`。 |
| `name` | 使用者希望顯示的名字，或 `null`。 |
| `bio` | 關於使用者的最多 160 個字元，或空字串。 |
| `avatar_url` | 256 像素的正方形 WebP 圖片，或 `null`。 |

**絕對不要用 `username` 來辨認使用者**。接手了釋出的使用者名稱的人，會在你的網站上進入原主人的帳戶。名稱和介紹是由人填寫的，
放進 HTML 之前請先跳脫。

現在為 `sub` 開啟你自己的工作階段。如果之後不再需要資料，就把存取權交還：

```bash
curl -X POST https://api.octomind.run/oauth/revoke -d token=REFRESH_TOKEN
```

## JavaScript 範例

它可以在任何具備標準 `fetch` 和 `crypto` 的伺服器上執行，
例如 Node.js 20、Bun、Deno 或 Cloudflare Workers。
如何在兩個函式之間保存 `state` 和 `verifier` 由你決定。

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

## 讓資料保持最新

最簡單的方法是每次登入時重新讀取資料。要在兩次登入之間讀取，請保存更新權杖，
並用 `grant_type=refresh_token`、`client_id` 和 `refresh_token` 在 `/oauth/token` 兌換。
每次兌換都會傳回一個新的更新權杖，並讓舊的失效。再次使用舊權杖會結束整個登入，因為被竊的權杖正是這樣現形的。

## 當使用者移除你的網站時

使用者登入過的每個網站都會一直列在 Octomind 的**偏好設定 → 應用程式和網站**中，即使你已經交還了存取權。
使用者可以隨時在那裡移除你的網站。移除後你的權杖立即失效。

我們不會把這件事通知你的網站，你網站上的工作階段需要由你來結束。因此請為工作階段設定結束日期，
並提供登出的方式。如果使用者之後再次登入，`sub` 和之前相同。

## 公開資料頁面

每個有使用者名稱的人在 `https://octomind.run/@USERNAME` 都有一個公開頁面。
你可以把人的名字連結到這個頁面，例如在留言旁邊。沒有使用者名稱就沒有頁面，這時請把名字顯示為純文字。

同樣的資訊向所有人開放，不需要權杖：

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

第一個值是錯誤，一切正常時為 `null`。沒有人使用的使用者名稱會傳回 404 和 `e_not_found`。
一個 IP 位址每分鐘可以查詢 120 次，超過後會收到帶 `Retry-After` 標頭的 429。

回應中沒有帳戶 ID，因為使用者名稱可能轉給另一個人。請繼續用 `sub` 辨認使用者。

## 錯誤

| 位置 | 回應 | 處理方式 |
|------|------|----------|
| 我們的頁面顯示「無法連接這個應用程式」 | 無法讀取 JSON 檔案，或 `redirect_uri` 不在其中 | 自己開啟該檔案的網址並核對各個值 |
| 回到你的網站時 | `access_denied` | 使用者拒絕了；讓對方保持未登入狀態 |
| 回到你的網站時 | `invalid_scope` | 只要求 `profile` |
| `/oauth/token` | `invalid_grant` | 代碼已被使用、超過 60 秒，或 verifier 不是同一個：重新開始 |
| `/oauth/userinfo` | 401 `invalid_token` | 權杖已過期，或使用者終止了存取權：重新登入 |
| `/oauth/userinfo` | 403 `insufficient_scope` | 該權杖是為 `profile` 以外的用途核發的 |

讀取 OAuth 伺服器設定的函式庫可以在 `https://api.octomind.run/.well-known/oauth-authorization-server` 找到我們的設定。
這是 OAuth，不是 OpenID Connect：沒有 `id_token`，scope `openid` 和 `email` 會被拒絕。
