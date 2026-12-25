# 動態 MCP 伺服器：在執行期新增 MCP 伺服器

當你在任務途中需要更多工具時，可以用內建的 `mcp` 工具在進行中的工作階段裡連接和管理 MCP 工具伺服器。本指南適合想決定哪些連線要保留給之後工作階段的使用者。

## 開始使用

`mcp` 工具位於 `runtime` 內建 MCP 伺服器中。你的角色必須包含該伺服器，並允許 `runtime:mcp` 或 `runtime:*`；在內建 tap 中，`octomind` 代理具備它；預設的 `assistant` 代理沒有。

```bash
octomind run octomind
```

新增伺服器前，先請 AI 檢視它現有的伺服器：

```text
List your MCP servers and tell me which are enabled.
```

AI 會用以下 JSON 引數物件呼叫 `mcp`。下面的 JSON 範例是工具引數，不是 shell 指令或斜線指令。

```json
{
  "action": "list"
}
```

結果把 `Configured servers:` 和 `Dynamic servers:` 分開列出。已設定的列包含伺服器類型和 `active` 標籤；動態列顯示啟用或停用狀態。兩者都包含儲存的工具篩選條件和持久化標記。已設定項目的 `active` 標籤並不是即時的健康檢查；請用 `/mcp health` 診斷連線。實際清單取決於你的角色、tap 和設定。

## 連接伺服器

`add` 只會註冊伺服器，不會連線；`enable` 則會連線、探索伺服器的工具，並把它們開放給 AI。動態註冊屬於目前的工作階段。

### stdio 伺服器（本機工具）

在已安裝 `octocode` 且它在 Octomind 行程的 PATH 上的情況下，可以這樣要求：

```text
Add a stdio MCP server named octocode using command octocode, args ["mcp", "--path=."],
and timeout_seconds 240. Then enable it and report the tool names returned by the server.
```

對應的 `mcp` 呼叫如下：

```json
{
  "action": "add",
  "name": "octocode",
  "server_type": "stdio",
  "command": "octocode",
  "args": [
    "mcp",
    "--path=."
  ],
  "timeout_seconds": 240
}
```

```json
{
  "action": "enable",
  "name": "octocode"
}
```

這裡使用預設設定範本中顯示的 Octocode 啟動引數。不要假設工具的數量或組合是固定的：請使用 `enable` 回傳的名稱，或查看 `/mcp list`。

`timeout_seconds` 是選用的，預設為 **30**。對工具呼叫而言，它是閒置期限，每次收到 MCP 進度就重新計算。只有在伺服器無法回報進度，或無法針對有上限的長時間工作回傳任務時，才調高它。

### HTTP 伺服器

對於你已在 `http://localhost:3000/mcp` 執行的 MCP 伺服器，請使用以下引數。把 URL 換成你伺服器實際的 MCP 端點；一般的 REST API URL 是不夠的。

```json
{
  "action": "add",
  "name": "my_http_server",
  "server_type": "http",
  "url": "http://localhost:3000/mcp"
}
```

```json
{
  "action": "enable",
  "name": "my_http_server"
}
```

動態工具不接受 `headers`、`env` 或 `cwd`。如果伺服器需要為這些欄位設定自訂值，請改用 TOML 定義。例如，把以下內容放進設定目錄中的 `.toml` 檔案，並用相符的角色重新啟動。啟動 Octomind 前請在環境中提供 `MY_MCP_TOKEN`。

```toml
[[mcp.servers]]
name = "my_http_server"
type = "http"
url = "http://localhost:3000/mcp"
headers = { Authorization = "Bearer {{ENV:MY_MCP_TOKEN}}" }
timeout_seconds = 30
tools = []
auto_bind = ["assistant"]
```

`auto_bind` 必須與完整的角色名稱完全相符。靜態伺服器設定請見[設定參考](../reference/03-config-reference.zh-tw.md)。

### 工具篩選

把想要的篩選條件傳給 `enable`，並使用伺服器清單中的實際名稱。例如，如果伺服器回報有 `semantic_search`，以下寫法只開放這個工具：

```json
{
  "action": "enable",
  "name": "octocode",
  "tools": [
    "semantic_search"
  ]
}
```

結尾的 `*` 比對名稱前綴；`tools: []` 開放全部清單。每次 `enable` 都是加到已開放的工具上，所以要縮小範圍時，請先 `disable` 該伺服器：

```json
{
  "action": "enable",
  "name": "octocode",
  "tools": [
    "semantic_*"
  ]
}
```

```json
{
  "action": "enable",
  "name": "octocode",
  "tools": []
}
```

目前的動態連線路徑會套用傳給 `enable` 的篩選條件。傳給 `add` 的 `tools` 值會存進伺服器設定，但動態 `enable` 本身不會套用它。此外，`enable` 的篩選條件也不會寫回儲存的設定：`persist` 儲存的是註冊的設定，而不是暫時的篩選條件。要做持久的限制，請在第一次註冊伺服器時就包含 `tools`，並把相同的篩選條件傳給 `enable`。例如，用這個 `add` 取代上面沒有限制的那個：

```json
{
  "action": "add",
  "name": "octocode",
  "server_type": "stdio",
  "command": "octocode",
  "args": [
    "mcp",
    "--path=."
  ],
  "timeout_seconds": 240,
  "tools": [
    "semantic_search"
  ]
}
```

持久化之後，請驗證下一個工作階段的工具清單。

## 持久化或中斷伺服器

如果伺服器確實有用，就把它持久化：

```json
{
  "action": "persist",
  "name": "octocode"
}
```

這會在 Octomind 的設定目錄中寫入 `mcp-octocode.toml`。從設定檔載入的伺服器也適用。

| 持久化當下的狀態 | 儲存的 `auto_bind` |
|---|---|
| 已啟用，且有目前角色 | 目前角色的確切名稱 |
| 已停用 | 清除；明確的角色 `server_refs` 仍可選取該伺服器 |

設定目錄在 macOS/Linux 上是 `~/.local/share/octomind/config`，Windows 上是 `%LOCALAPPDATA%/octomind/config`。如果設定了 `OCTOMIND_DATA_DIR`，則是 `$OCTOMIND_DATA_DIR/config`。即使 `OCTOMIND_CONFIG_PATH` 讓啟動時載入不同目錄，`persist` 仍一律寫到這裡。測試持久化時請使用一般的資料目錄：

```bash
OCTOMIND_DATA_DIR="$PWD/.octomind-data" octomind run octomind
```

持久化的 `mcp-*.toml` 檔案在一般設定檔之後載入，並覆蓋同名伺服器。停用伺服器只影響當下可用的工具介面，不會改寫已儲存的設定：

```json
{
  "action": "disable",
  "name": "octocode"
}
```

要停止使用伺服器並移除儲存的覆寫，請分別呼叫以下兩項：

```json
{
  "action": "unpersist",
  "name": "octocode"
}
```

```json
{
  "action": "remove",
  "name": "octocode"
}
```

`unpersist` 只刪除 `mcp-octocode.toml`；它不會中斷正在執行的伺服器，也不會移除其他設定檔中的宣告。`remove` 取消註冊動態項目並清理它的行程，但不刪除已儲存的 TOML。

## 常見問題

**為什麼我不能輸入 `/mcp add`？** 管理伺服器的是 `mcp` 工具。供人使用的 `/mcp` 指令用來檢視它們，只支援 `info`（預設）、`list`、`full`、`health`、`dump` 和 `validate`：

```text
/mcp
/mcp list
/mcp full
/mcp health
/mcp dump
/mcp validate
```

**為什麼啟用失敗或沒有開放任何工具？** stdio 請檢查執行檔和引數，HTTP 請檢查真正的 MCP 端點和驗證。用 `/mcp health` 和 `/mcp full`，並拿篩選字串與回傳的工具名稱比對。如果連 `mcp` 本身都找不到，請檢查角色的 `server_refs` 和 `allowed_tools` 是否包含 `runtime` 存取權。tap 代理需要 `runtime` 能力。

**為什麼下一個工作階段伺服器又回來了？** `disable` 和 `remove` 不會變更已儲存的設定。用 `unpersist` 移除持久化的覆寫，並檢查是否有其他宣告或明確的角色引用。

## MCP 管理參考

| 動作 | `action` 以外的引數 | 效果 |
|---|---|---|
| `list` | 無 | 顯示已設定和動態伺服器及其狀態 |
| `add` | `name`、`server_type`；stdio 用 `command`，HTTP 用 `url` | 註冊但不連線；選用 `args`、`tools`、`timeout_seconds` |
| `enable` | `name`，選用 `tools` | 連線並以提供的篩選條件啟用探索到的工具 |
| `disable` | `name` | 停用工具但保留註冊 |
| `remove` | `name` | 移除動態註冊；不編輯設定檔 |
| `persist` | `name` | 儲存註冊的設定，設定或清除 `auto_bind` |
| `unpersist` | `name` | 刪除對應的 `mcp-<name>.toml` 覆寫 |

要在工作階段中建立代理，請使用 `tap` 並帶 `action="create"`；代理的設定與執行請見[多代理委派](05-multi-agent-delegation.zh-tw.md)。

實作：[runtime 伺服器管理](../../src/mcp/runtime/dynamic.rs)、[工具清單與篩選](../../src/mcp/server.rs)，以及[角色／伺服器選擇](../../src/config/mcp.rs)。

## 另請參閱

- [設定參考](../reference/03-config-reference.zh-tw.md)
- [工作階段指令](../reference/02-session-commands.zh-tw.md)
- [多代理委派](05-multi-agent-delegation.zh-tw.md)