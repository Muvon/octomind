# Вход через Octomind: авторизуйте людей на своём сайте

Позвольте людям входить на ваш сайт или в приложение с уже имеющимся аккаунтом Octomind. Вы получаете их публичный
профиль, но никогда не их почту. Профиль — это постоянный идентификатор, имя пользователя, имя, краткое
описание и картинка. Выданный вам доступ не может открыть их агентов, разговоры, файлы или деньги.

Вам не нужны ни API-ключ, ни секрет клиента, ни наше одобрение. Ваш сайт описывает себя в одном небольшом JSON-файле.
Это стандартный поток OAuth 2.1 с кодом авторизации и PKCE: человек соглашается на нашей странице, возвращается на вашу
с одноразовым кодом, и ваш сервер обменивает код на профиль. PKCE — это одноразовый секрет, который привязывает код к
тому визиту браузера, в котором его запросили.

## Как проходит вход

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

Человек без аккаунта Octomind может создать его по пути, бесплатно, с помощью кода из письма. Человек без имени
пользователя выбирает его перед тем, как согласиться.

## Файл, описывающий ваш сайт

Разместите JSON-файл на своём сайте по `https`-адресу, который не меняется. Этот адрес и есть ваш `client_id`.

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

- `client_id` — это в точности адрес самого файла, не более 255 символов, с путём после домена и без порта.
- `client_name` — это то, что человек читает на нашей странице, не более 100 символов.
- `redirect_uris` перечисляет все адреса, на которые мы можем вернуть человека, не более 10. Они сравниваются
  посимвольно.
- Файл общедоступен, не больше 10 КБ и отдаётся со статусом 200 без перенаправления.

Мы храним копию файла один час, поэтому изменение может начать действовать только через это время.

### Во время разработки

У вашего компьютера нет публичного `https`-адреса, поэтому один раз зарегистрируйте тестовое приложение и используйте
`client_id` из ответа:

```bash
curl -X POST https://api.octomind.run/oauth/register \
  -H 'Content-Type: application/json' \
  -d '{"client_name":"Example (local)","redirect_uris":["http://localhost:3000/auth/callback"]}'
```

Обычный `http` принимается только для `localhost`, `127.0.0.1` и `[::1]`. Порт может отличаться от зарегистрированного.

## Шаг 1: отправьте человека в Octomind

Для каждого входа создайте два случайных значения и храните их там, откуда вернуть их сможет только этот браузер,
например в cookie с `HttpOnly`:

- `state`, доказывающий, что ответ относится к этому визиту;
- `code_verifier`, от 43 до 128 букв, цифр или `-._~`.

Затем перенаправьте браузер на `https://octomind.run/app/connect` с такими параметрами:

| Параметр | Значение |
|----------|----------|
| `response_type` | `code` |
| `client_id` | адрес вашего JSON-файла |
| `redirect_uri` | один из ваших `redirect_uris` |
| `scope` | `profile` и ничего больше |
| `state` | ваше случайное значение |
| `code_challenge` | SHA-256 от `code_verifier` в base64url без `=` |
| `code_challenge_method` | `S256` |

Запрашивайте только `profile`. Любой другой scope превращает запрос в запрос доступа к агентам человека, и тогда наша
страница спрашивает его именно об этом.

## Шаг 2: примите человека обратно

Он возвращается на ваш `redirect_uri` с `code`, `state` и `iss`. Прежде чем использовать код, проверьте, что `state` —
это сохранённое вами значение, а `iss` равен `https://api.octomind.run`. Если человек отказался, вместо кода вы получите
`error=access_denied`.

Обменяйте код в течение 60 секунд. Он действует один раз:

```bash
curl -X POST https://api.octomind.run/oauth/token \
  -d grant_type=authorization_code \
  -d client_id=https://example.com/oauth/client.json \
  -d redirect_uri=https://example.com/auth/callback \
  -d code=CODE \
  -d code_verifier=CODE_VERIFIER
```

В ответе есть `access_token`, действующий один час, и `refresh_token`, действующий 30 дней.

## Шаг 3: прочитайте профиль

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

| Поле | Что означает |
|------|--------------|
| `sub` | Постоянный идентификатор аккаунта. Узнавайте человека по нему. |
| `username` | Публичное имя, уникальное в каждый момент времени. Человек может изменить или удалить его, а позже его может занять кто-то другой. `null`, если имени нет. |
| `name` | Имя, которое человек хочет показывать, или `null`. |
| `bio` | До 160 символов о человеке или пустая строка. |
| `avatar_url` | Квадратная картинка WebP размером 256 пикселей или `null`. |

**Никогда не узнавайте человека по `username`.** Тот, кто займёт освободившееся имя пользователя, попал бы в аккаунт
прежнего владельца на вашем сайте. Имена и описания пишут люди, поэтому экранируйте их, прежде чем вставлять в HTML.

Теперь начните собственную сессию для `sub`. Если профиль вам больше не понадобится, верните доступ:

```bash
curl -X POST https://api.octomind.run/oauth/revoke -d token=REFRESH_TOKEN
```

## Пример на JavaScript

Он работает на любом сервере со стандартными `fetch` и `crypto`, например на Node.js 20, Bun, Deno или Cloudflare
Workers. Как хранить `state` и `verifier` между двумя функциями, решаете вы.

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

## Как поддерживать профиль актуальным

Проще всего читать профиль заново при каждом входе. Чтобы читать его между входами, сохраните токен обновления и
обменяйте его на `/oauth/token` с `grant_type=refresh_token`, `client_id` и `refresh_token`. Каждый обмен возвращает
новый токен обновления и отменяет старый. Повторное использование старого токена завершает весь вход, потому что так
выдаёт себя украденный токен.

## Когда человек удаляет ваш сайт

Каждый сайт, на который человек входил, остаётся в списке Octomind в разделе **настройки → приложения и сайты**, даже
после того как вы вернули доступ. Человек может в любой момент удалить там ваш сайт. После этого ваши токены сразу
перестают работать.

Мы не сообщаем об этом вашему сайту, а сессию на своём сайте завершаете вы сами. Поэтому задайте сессиям срок окончания
и дайте возможность выйти. Если позже человек войдёт снова, `sub` будет тем же, что и раньше.

## Публичные страницы профиля

У каждого, у кого есть имя пользователя, есть публичная страница по адресу `https://octomind.run/@USERNAME`. Вы можете
сделать имя человека ссылкой на неё, например рядом с комментарием. Без имени пользователя страницы нет, поэтому
покажите имя обычным текстом.

Та же информация открыта всем, без токена:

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

Первое значение — это ошибка, `null`, если всё прошло хорошо. Имя пользователя, которого ни у кого нет, даёт 404 с
`e_not_found`. С одного IP-адреса можно отправить 120 запросов в минуту, после этого придёт 429 с заголовком
`Retry-After`.

В ответе нет идентификатора аккаунта, потому что имя пользователя может перейти к другому человеку. Продолжайте узнавать
людей по `sub`.

## Ошибки

| Где | Ответ | Что делать |
|-----|-------|------------|
| наша страница пишет, что это приложение подключить нельзя | JSON-файл не удалось прочитать, или `redirect_uri` в нём нет | сами откройте адрес файла и сравните значения |
| снова на вашем сайте | `access_denied` | человек отказался; не авторизуйте его |
| снова на вашем сайте | `invalid_scope` | запрашивайте только `profile` |
| `/oauth/token` | `invalid_grant` | код уже использован, старше 60 секунд или verifier другой: начните заново |
| `/oauth/userinfo` | 401 `invalid_token` | срок токена истёк или человек прекратил доступ: авторизуйте заново |
| `/oauth/userinfo` | 403 `insufficient_scope` | токен выдан для чего-то другого, не для `profile` |

Библиотеки, читающие настройки OAuth-серверов, находят наши по адресу
`https://api.octomind.run/.well-known/oauth-authorization-server`. Это OAuth, а не OpenID Connect: `id_token` нет, а
scope `openid` и `email` отклоняются.
