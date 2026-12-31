# Octomindでログイン：サイトに利用者をログインさせる

利用者がすでに持っているOctomindアカウントで、あなたのサイトやアプリにログインできるようにします。受け取れるのは公開プロフィールです。変わらないID、ユーザー名、名前、短い自己紹介、画像が含まれます。メールアドレスを受け取ることは決してなく、付与されるアクセス権では、利用者のエージェント、会話、ファイル、お金を開くことはできません。

APIキーも、クライアントシークレットも、私たちの承認も要りません。サイトは小さなJSONファイル1つで自分を説明します。手順は、PKCEを使うOAuth 2.1の標準的な認可コードフローです。利用者が私たちのページで同意し、一度だけ使えるコードを持ってあなたのページに戻り、あなたのサーバーがそのコードをプロフィールと交換します。PKCEは、コードを要求したブラウザーの訪問にそのコードを結び付ける、使い捨ての秘密です。

## ログインの流れ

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

Octomindアカウントを持たない人は、途中でメールに届くコードを使って無料で作れます。ユーザー名がない人は、同意する前に決めます。

## サイトを説明するファイル

サイトの、変わることのない`https`アドレスにJSONファイルを置きます。そのアドレスが`client_id`になります。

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

- `client_id`はファイル自体のアドレスと完全に同じで、最大255文字です。ドメインの後にパスがあり、ポートはありません。
- `client_name`は利用者が私たちのページで目にする名前で、最大100文字です。
- `redirect_uris`には、利用者を戻してよいアドレスをすべて、最大10個まで並べます。1文字ずつ比較されます。
- ファイルは公開され、最大10 KBで、リダイレクトせずにステータス200で応答します。

ファイルのコピーは1時間保持するため、変更が反映されるまでそれだけかかることがあります。

### 開発中

手元のコンピューターには公開の`https`アドレスがないため、テスト用アプリを一度登録し、応答に含まれる`client_id`を使います。

```bash
curl -X POST https://api.octomind.run/oauth/register \
  -H 'Content-Type: application/json' \
  -d '{"client_name":"Example (local)","redirect_uris":["http://localhost:3000/auth/callback"]}'
```

暗号化なしの`http`が使えるのは、`localhost`、`127.0.0.1`、`[::1]`だけです。ポートは登録したものと異なっていてもかまいません。

## ステップ1：利用者をOctomindへ送る

ログインのたびに乱数値を2つ作り、このブラウザーだけが持ち帰れる場所、たとえば`HttpOnly` cookieに保存します。

- `state`：応答がこの訪問のものであることを示します。
- `code_verifier`：43文字から128文字の英字、数字、または`-._~`。

次に、以下のパラメーターを付けてブラウザーを`https://octomind.run/app/connect`へリダイレクトします。

| パラメーター | 値 |
|--------------|----|
| `response_type` | `code` |
| `client_id` | JSONファイルのアドレス |
| `redirect_uri` | `redirect_uris`のいずれか |
| `scope` | `profile`のみ |
| `state` | 作った乱数値 |
| `code_challenge` | `code_verifier`のSHA-256を、`=`なしのbase64urlにしたもの |
| `code_challenge_method` | `S256` |

要求するのは`profile`だけにしてください。ほかのscopeを指定すると、利用者のエージェントへのアクセスを求めるリクエストになり、私たちのページは代わりにそれについて尋ねます。

## ステップ2：利用者を迎える

利用者は`code`、`state`、`iss`を持って`redirect_uri`に戻ります。コードを使う前に、`state`が保存した値であること、`iss`が`https://api.octomind.run`であることを確認してください。利用者が拒否した場合は、コードの代わりに`error=access_denied`が返ります。

コードは60秒以内に交換してください。使えるのは一度だけです。

```bash
curl -X POST https://api.octomind.run/oauth/token \
  -d grant_type=authorization_code \
  -d client_id=https://example.com/oauth/client.json \
  -d redirect_uri=https://example.com/auth/callback \
  -d code=CODE \
  -d code_verifier=CODE_VERIFIER
```

応答には、1時間有効な`access_token`と、30日間有効な`refresh_token`が含まれます。

## ステップ3：プロフィールを読む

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

| フィールド | 意味 |
|------------|------|
| `sub` | アカウントの変わらないIDです。利用者を識別するにはこれを使います。 |
| `username` | 公開名で、どの時点でも重複しません。利用者は変更や削除ができ、後で別の人が使うこともあります。ない場合は`null`です。 |
| `name` | 表示してほしい名前、または`null`。 |
| `bio` | 利用者についての最大160文字の文章、または空文字列。 |
| `avatar_url` | 256ピクセルの正方形のWebP画像、または`null`。 |

**利用者を`username`で識別することは絶対にしないでください**。空いたユーザー名を取得した人が、あなたのサイトで前の持ち主のアカウントに入れてしまいます。名前や自己紹介は人が書くものなので、HTMLに入れる前にエスケープしてください。

次に、`sub`に対して自分のセッションを開始します。プロフィールがもう要らなければ、アクセス権を返します。

```bash
curl -X POST https://api.octomind.run/oauth/revoke -d token=REFRESH_TOKEN
```

## JavaScriptの例

Node.js 20、Bun、Deno、Cloudflare Workersなど、標準の`fetch`と`crypto`があるサーバーならどれでも動きます。2つの関数の間で`state`と`verifier`をどう保存するかは、あなたに任されています。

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

## プロフィールを最新に保つ

いちばん簡単なのは、ログインのたびにプロフィールを読み直すことです。ログインの合間に読むには、リフレッシュトークンを保存し、`/oauth/token`に`grant_type=refresh_token`、`client_id`、`refresh_token`を渡して交換します。交換するたびに新しいリフレッシュトークンが返り、古いものは無効になります。古いものを再び使うと、ログイン全体が終了します。盗まれたトークンはこうして発覚するからです。

## 利用者があなたのサイトを削除したとき

利用者がログインしたウェブサイトは、あなたがアクセスを返した後も、Octomindの**設定 → アプリとウェブサイト**に一覧として残ります。利用者はいつでもそこからあなたのサイトを削除できます。削除すると、あなたのトークンはすぐに使えなくなります。

私たちはあなたのサイトにそのことを知らせません。あなたのサイト側のセッションは、あなたが終了してください。そのため、セッションには有効期限を設け、ログアウトする手段を用意してください。利用者が後でもう一度ログインしても、`sub`は以前と同じです。

## 公開プロフィールページ

ユーザー名を持つ人には、`https://octomind.run/@USERNAME`に公開ページがあります。たとえばコメントの横で、人の名前からこのページにリンクできます。ユーザー名がなければページはないので、名前は普通のテキストとして表示してください。

同じ情報は、トークンなしで誰でも取得できます。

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

最初の値はエラーで、問題がなければ`null`です。誰も持っていないユーザー名は404と`e_not_found`になります。1つのIPアドレスからは1分間に120回まで問い合わせでき、それを超えると`Retry-After`ヘッダー付きの429が返ります。

ユーザー名は別の人に移ることがあるため、応答にアカウントIDは含まれません。引き続き`sub`で利用者を識別してください。

## エラー

| 場所 | 応答 | 対処 |
|------|------|------|
| 私たちのページに「このアプリは接続できません」と出る | JSONファイルを読めないか、`redirect_uri`がその中にない | ファイルのアドレスを自分で開き、値を見比べる |
| あなたのサイトに戻ったとき | `access_denied` | 利用者が拒否した。ログアウトのままにする |
| あなたのサイトに戻ったとき | `invalid_scope` | `profile`だけを要求する |
| `/oauth/token` | `invalid_grant` | コードが使用済み、60秒を過ぎた、またはverifierが別のもの。最初からやり直す |
| `/oauth/userinfo` | 401 `invalid_token` | トークンが期限切れか、利用者がアクセスを終了した。もう一度ログインしてもらう |
| `/oauth/userinfo` | 403 `insufficient_scope` | トークンが`profile`以外の用途で発行された |

OAuthサーバーの設定を読むライブラリは、`https://api.octomind.run/.well-known/oauth-authorization-server`で私たちの設定を見つけます。これはOAuthであり、OpenID Connectではありません。`id_token`はなく、scopeの`openid`と`email`は拒否されます。
