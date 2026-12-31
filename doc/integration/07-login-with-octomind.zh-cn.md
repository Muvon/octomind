# 使用 Octomind 登录：让用户登录你的网站

让人们用已有的 Octomind 账户登录你的网站或应用。你会得到他们的公开资料：永久 ID、用户名、姓名、简短介绍和头像。你永远拿不到他们的邮箱，
你获得的访问权限也无法打开他们的智能体、对话、文件或资金。

你不需要 API 密钥、客户端密钥，也不需要我们的批准。你的网站用一个小小的 JSON 文件描述自己。
整个流程是带 PKCE 的标准 OAuth 2.1 授权码流程：用户在我们的页面上同意，带着一次性代码回到你的页面，你的服务器用代码换取资料。
PKCE 是一个一次性密钥，把代码与请求它的那次浏览器访问绑定在一起。

## 登录的过程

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

没有 Octomind 账户的人可以在途中用邮件验证码免费注册一个。没有用户名的人要在同意之前先选一个。

## 描述你网站的文件

在你的网站上放一个 JSON 文件，位于一个不会改变的 `https` 地址。这个地址就是你的 `client_id`。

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

- `client_id` 就是这个文件本身的地址，最多 255 个字符，域名后要有路径，且不带端口。
- `client_name` 是用户在我们页面上看到的内容，最多 100 个字符。
- `redirect_uris` 列出我们可以把用户送回的所有地址，最多 10 个。它们逐字符比较。
- 文件是公开的，最大 10 KB，并以状态码 200 响应，不做重定向。

我们会把文件的副本保留一小时，所以改动可能要这么久才会生效。

### 开发期间

你的电脑没有公开的 `https` 地址，因此请注册一次测试应用，并使用响应中的 `client_id`：

```bash
curl -X POST https://api.octomind.run/oauth/register \
  -H 'Content-Type: application/json' \
  -d '{"client_name":"Example (local)","redirect_uris":["http://localhost:3000/auth/callback"]}'
```

只有 `localhost`、`127.0.0.1` 和 `[::1]` 接受不加密的 `http`。端口可以与注册时的不同。

## 第 1 步：把用户送到 Octomind

每次登录都生成两个随机值，并把它们存放在只有这个浏览器能带回来的地方，例如 `HttpOnly` cookie 中：

- `state`，用于证明回应属于这次访问；
- `code_verifier`，由 43 到 128 个字母、数字或 `-._~` 组成。

然后带上以下参数，把浏览器重定向到 `https://octomind.run/app/connect`：

| 参数 | 值 |
|------|----|
| `response_type` | `code` |
| `client_id` | 你的 JSON 文件的地址 |
| `redirect_uri` | 你的 `redirect_uris` 之一 |
| `scope` | `profile`，且仅此一项 |
| `state` | 你的随机值 |
| `code_challenge` | `code_verifier` 的 SHA-256，用不带 `=` 的 base64url 表示 |
| `code_challenge_method` | `S256` |

只请求 `profile`。任何其他 scope 都会使请求变成访问用户智能体的请求，我们的页面就会改为询问用户这件事。

## 第 2 步：接回用户

用户带着 `code`、`state` 和 `iss` 返回你的 `redirect_uri`。使用代码之前，请确认 `state` 是你保存的值，
且 `iss` 是 `https://api.octomind.run`。如果用户拒绝了，你收到的不是代码，而是 `error=access_denied`。

请在 60 秒内兑换代码。它只能用一次：

```bash
curl -X POST https://api.octomind.run/oauth/token \
  -d grant_type=authorization_code \
  -d client_id=https://example.com/oauth/client.json \
  -d redirect_uri=https://example.com/auth/callback \
  -d code=CODE \
  -d code_verifier=CODE_VERIFIER
```

响应中包含有效期一小时的 `access_token` 和有效期 30 天的 `refresh_token`。

## 第 3 步：读取资料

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

| 字段 | 含义 |
|------|------|
| `sub` | 账户的永久 ID。用它来识别用户。 |
| `username` | 用户的公开名称，任一时刻都是唯一的。用户可以更改或删除它，之后别人也可以使用它。没有时为 `null`。 |
| `name` | 用户希望显示的名字，或 `null`。 |
| `bio` | 关于用户的最多 160 个字符，或空字符串。 |
| `avatar_url` | 256 像素的正方形 WebP 图片，或 `null`。 |

**永远不要用 `username` 来识别用户**。接手了空出来的用户名的人，会在你的网站上进入原主人的账户。名称和介绍是由人填写的，
放进 HTML 之前请先转义。

现在为 `sub` 开启你自己的会话。如果以后不再需要资料，就把访问权限交还：

```bash
curl -X POST https://api.octomind.run/oauth/revoke -d token=REFRESH_TOKEN
```

## JavaScript 示例

它可以在任何带有标准 `fetch` 和 `crypto` 的服务器上运行，
例如 Node.js 20、Bun、Deno 或 Cloudflare Workers。
如何在两个函数之间保存 `state` 和 `verifier` 由你决定。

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

## 保持资料最新

最简单的办法是每次登录时重新读取资料。要在两次登录之间读取，请保存刷新令牌，
并用 `grant_type=refresh_token`、`client_id` 和 `refresh_token` 在 `/oauth/token` 兑换。
每次兑换都会返回一个新的刷新令牌，并使旧的失效。再次使用旧令牌会结束整个登录，因为被盗的令牌正是这样暴露的。

## 当用户移除你的网站时

用户登录过的每个网站都会一直列在 Octomind 的**设置 → 应用和网站**中，即使你已经交还了访问权限。
用户可以随时在那里移除你的网站。移除后你的令牌立即失效。

我们不会把这件事通知你的网站，你网站上的会话需要由你来结束。因此请为会话设置结束日期，
并提供退出登录的方式。如果用户以后再次登录，`sub` 和以前相同。

## 公开资料页

每个有用户名的人在 `https://octomind.run/@USERNAME` 都有一个公开页面。
你可以把人的名字链接到这个页面，例如在评论旁边。没有用户名就没有页面，这时请把名字显示为纯文本。

同样的信息向所有人开放，不需要令牌：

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

第一个值是错误，一切正常时为 `null`。没有人使用的用户名返回 404 和 `e_not_found`。
一个 IP 地址每分钟可以请求 120 次，超过后会收到带 `Retry-After` 标头的 429。

回应中没有账户 ID，因为用户名可能转给另一个人。请继续用 `sub` 识别用户。

## 错误

| 位置 | 回应 | 处理办法 |
|------|------|----------|
| 我们的页面显示“无法连接此应用” | 无法读取 JSON 文件，或 `redirect_uri` 不在其中 | 自己打开该文件的地址并核对各个值 |
| 回到你的网站时 | `access_denied` | 用户拒绝了；让其保持未登录状态 |
| 回到你的网站时 | `invalid_scope` | 只请求 `profile` |
| `/oauth/token` | `invalid_grant` | 代码已被使用、超过 60 秒，或 verifier 不是同一个：重新开始 |
| `/oauth/userinfo` | 401 `invalid_token` | 令牌已过期，或用户终止了访问权限：重新登录 |
| `/oauth/userinfo` | 403 `insufficient_scope` | 该令牌是为 `profile` 以外的用途签发的 |

读取 OAuth 服务器设置的库可以在 `https://api.octomind.run/.well-known/oauth-authorization-server` 找到我们的设置。
这是 OAuth，不是 OpenID Connect：没有 `id_token`，scope `openid` 和 `email` 会被拒绝。
