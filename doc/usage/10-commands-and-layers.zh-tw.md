# 自訂指令、代理和提示詞範本

你可以為 Octomind 加入自訂指令、ACP 子代理和提示詞範本，方法是在設定目錄中的 TOML 檔案裡定義它們。

## 開始使用

內建的 `reduce` 指令會透過本機的 `reduce` 角色壓縮對話歷史。在已經開啟的工作階段中，可以這樣執行：

```text
/run
/run reduce
```

在 Unix 上，你可以[重新載入設定](03-configuration.zh-tw.md#reload-a-running-process-unix)，藉此載入指向既有角色的指令。如果這次變更新增了 `[[roles]]` 項目（例如下面的 `analysis`），整次重新載入都會被拒絕，這時請改為重新啟動 Octomind。全新啟動的方式如下：

```bash
octomind run assistant
```

設定檔的位置和載入規則請參閱[設定參考](../reference/03-config-reference.zh-tw.md)。

## 擴充類型

- **指令**：由 ACP 執行的步驟，你用 `/run <name>` 互動觸發（`[[commands]]`）。
- **代理**：已安裝的或工作階段私有的 tap 角色，透過 `orchestration:tap` 把工作委派給它們。
- **提示詞**：可重複使用的提示詞範本，用 `/prompt <name>` 排入佇列（`[[prompts]]`）。

這些全部都由使用者定義（或由 tap 提供）。預設設定附帶一個指令（`reduce`）和一個代理（`context_gatherer`）。

## 自訂指令

指令用 `/run <name> [input]` 執行，並透過 ACP（Agent Client Protocol）運作。模型、系統提示詞和 MCP 工具的存取權都寫在 `[[roles]]` 設定裡，指令則透過 `command` 欄位引用角色。

寫成 `octomind acp <role>` 的指令會在工作階段本身的行程內執行，因此不會另外啟動任何程式。其他程式則會以子行程啟動，而且必須透過 stdio 使用 ACP 通訊。哪些情況下 `octomind acp` 仍會有自己的獨立行程，請參閱[代理委派](../integration/02-acp-protocol.zh-tw.md#agent-delegation)。

### 設定

下面是一個示範用的自訂指令。它並不是預設附帶的指令，而且需要在 `[[roles]]` 中有對應的 `analysis` 角色（請見下面的角色範例）：

```toml
[[commands]]
name = "analysis"
description = "Analyze the previous response and current request"
command = "octomind acp analysis"
input_mode = "last"
output_mode = "append"
output_role = "assistant"
```

`input_mode`、`output_mode` 和 `output_role` **三個欄位都是必填的**：它們沒有 serde 預設值，省略任何一個都會造成 TOML 解析錯誤。只有 `workdir` 有預設值（`"."`）。

### 輸入模式

輸入模式決定指令會收到哪些對話內容：

| 模式 | 說明 |
|------|-------------|
| `"last"` | 你明確給定的輸入加上最後一則助理回應；如果輸入是空的，則使用最後一則助理回應，或最後一個由使用者實際提出的任務 |
| `"all"` | 依時間順序排列、不含系統訊息的對話紀錄，後面接上目前的任務 |
| `"summary"` | 把助理的文字串接起來並截斷至 2000 字元，再加上目前的輸入和一段要求摘要的指示 |

### 輸出模式

輸出模式決定指令的輸出如何影響工作階段：

| 模式 | 說明 |
|------|-------------|
| `"none"` | 只做中間處理，不修改工作階段 |
| `"append"` | 把輸出當作一則新訊息加入工作階段 |
| `"replace"` | 保留第一則系統訊息，重新建立歡迎訊息和指示，並插入指令的所有輸出 |
| `"last"` | 只把最後一則回應附加到工作階段（忽略其他輸出） |
| `"restart"` | 清除所有訊息，只插入指令的最後一則輸出 |

### 指令欄位

| 欄位 | 型別 | 必填 | 說明 |
|-------|------|----------|-------------|
| `name` | string | 是 | 指令名稱，也就是在 `/run` 後面輸入的字 |
| `description` | string | 是 | 給人閱讀的用途說明（會顯示在說明文字中） |
| `command` | string | 是 | 要執行的 ACP 指令：`octomind acp <role_name>` |
| `workdir` | string | 否 | 工作目錄（唯一有預設值的欄位：`"."`）。相對路徑會以工作階段的工作目錄為基準解析。 |
| `input_mode` | string | 是 | `"last"`、`"all"` 或 `"summary"` |
| `output_mode` | string | 是 | `"none"`、`"append"`、`"replace"`、`"last"`、`"restart"` |
| `output_role` | string | 是 | `"assistant"` 或 `"user"`，也就是輸出訊息使用的角色。沒有預設值，必須明確設定。 |

`command` 欄位會依空白字元切分成執行檔和引數，並不會交給 shell 解讀，因此請不要在其中加入 shell 引號、管線或環境變數指定。如果啟動邏輯比較複雜，請讓 `command` 指向一個負責啟動 ACP 伺服器的包裝程式。模型、系統提示詞和工具存取權由 ACP 子行程的角色決定。

下面是一個角色定義範例（可以寫在設定檔中，也可以來自 tap），也就是上面 `analysis` 指令所指向的角色：
```toml
[[roles]]
name = "analysis"
system = "Analyze the supplied code or requirements. Identify assumptions, concrete risks, and next steps."
welcome = ""

[roles.model]
name = "openai:gpt-5.6-luna"

[roles.mcp]
server_refs = []
allowed_tools = []
```

### 用法

```text
/run
/run analysis Check the assumptions in this design
```

`/run` 透過 `Config::get_role_config` 解析指令；目前的設定合併機制會把全域的 `[[commands]]` 集合提供給各個角色。父工作階段使用目前角色解析出的指令集，再由 `command` 中的執行檔指定子角色。指令名稱後面的其他文字會成為傳給指令的明確輸入；如果沒有寫任何文字，`/run` 會帶入最後一個由使用者實際提出的任務。工作階段和請求層級的花費檢查可能會在子行程啟動前就拒絕執行。

## 代理

如何建立、執行和儲存專家代理，請參閱[把工作委派給 tap 角色](../use-cases/05-multi-agent-delegation.zh-tw.md)。

## 提示詞範本

你可以用 `/prompt <name>` 把可重複使用的提示詞送進工作階段。提示詞文字會排入工作階段的收件匣，主迴圈在下一回合把它當作一般的**使用者訊息**取出，所以 AI 會把它當成一個新的使用者回合來回應，而不是默默附加在對話後面。範本會原封不動地送出：目前尚未實作提示詞範本的變數替換（`{role}`、`{model}` 等）。

`description` 欄位是選填的；下面的範例有填寫，但你也可以省略。

```toml
[[prompts]]
name = "review"
description = "Request code review with focus on best practices"
prompt = """Please review the code above focusing on:
- Code quality and best practices
- Security considerations
- Performance implications"""

[[prompts]]
name = "explain"
description = "Ask for detailed explanation"
prompt = "Please provide a detailed explanation of the code/concept above."

[[prompts]]
name = "test"
description = "Request test cases"
prompt = """Please help create comprehensive tests:
- Unit test cases
- Edge cases and error conditions
- Integration test considerations"""
```

### 用法

```text
/prompt
/prompt review
```

## 常見問題

**為什麼 `/run` 的清單裡沒有我的指令？** 請確認指令寫在 `[[commands]]` 中。如果它指向的角色已經存在，在 Unix 上重新載入設定，或重新啟動 Octomind 即可。如果你同時新增了 `[[roles]]` 項目，整次重新載入會被拒絕，這時必須重新啟動。之後再執行一次 `/run`，列出已載入的指令。

**為什麼指令啟動失敗？** 請確認它的執行檔已經安裝，而且它的角色可以解析得到。定義指令並不會同時定義角色。

```bash
octomind acp analysis --help
```

這個指令只檢查命令列語法，並不會啟動或驗證自訂角色。要確認能否執行，請開啟一個工作階段，用少量輸入呼叫該指令：

```text
/run analysis Summarize the assumptions in the previous answer
```

**為什麼 replace 把我的對話移除了？** `output_mode = "replace"` 會保留第一則系統訊息、重新建立歡迎訊息和指示，並用指令的輸出取代原本的對話。如果你需要保留對話，請使用 `append`。

## 原始碼參考

- [內建定義](../../config-templates/default.toml)
- [指令欄位與輸入準備](../../src/session/layers/layer_trait.rs)
- [指令輸出模式](../../src/session/chat/command_executor.rs)
- [代理執行](../../src/acp/driver.rs)
- [提示詞佇列](../../src/session/chat/session/commands/prompt.rs)

## 另請參閱

- [MCP 工具](07-mcp-tools.zh-tw.md)
- [脈絡壓縮](08-compression.zh-tw.md)
- [工作流程](09-workflows.zh-tw.md)
- [角色](06-roles.zh-tw.md)
- [編輯器整合](12-editor-integration.zh-tw.md)
