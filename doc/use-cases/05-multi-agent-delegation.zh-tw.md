# 把工作委派給 tap 角色

授予協調者 orchestration 伺服器和 `orchestration:tap` 工具，它就能在背景執行已安裝的角色，並讀取它們的回覆。

要啟動已安裝的角色，請呼叫 `tap`：

```json
{"action": "run", "prompt": "Audit src/auth/ for security bugs. Do not edit files. Return file:line evidence and concrete failure scenarios."}
```

Octomind 會把提示詞比對到最合適的已安裝代理並啟動它；回覆會指出比對到的 `role` 和 `title`。如果沒有代理合適，`run` 不會啟動任何東西，而是回傳錯誤並列出最接近的幾個。如果使用者或你的指示指定了角色，請直接在 `role` 傳入該確切名稱。它不必出現在建議清單中；Tap 會啟動指定的角色，或回報無法啟動的原因。

`run` 在背景啟動並回傳其 ID。完成後，結果會以一則標有 ID 和角色的新訊息送進你的工作階段。用以下引數可以檢視、傳訊、接續或停止它：

```json
{"action": "list"}
```

代理執行中時，可送出後續訊息供它下一個可用回合處理。它會繼續處理目前的回合，並在同一對話中收到排隊的訊息：

```json
{"action": "send", "session": "RUN_ID", "prompt": "Also check cancellation and report any uncovered races."}
```

它完成後，用 `run` 接續：

```json
{"action": "run", "session": "RUN_ID", "prompt": "Recheck the highest-severity finding and report the evidence."}
```

```json
{"action": "stop", "session": "RUN_ID"}
```

宣告 `orchestration` 能力的代理可以啟動自己的副本：把 `role` 設為自己的名稱，或在它接觸不到其他代理時省略 `role`。加上 `"readonly": true` 可啟動唯讀副本，只做偵察或審查，不變更檔案。多個可寫入的副本可以同時處理互不重疊的檔案。副本不能再啟動副本。

`list` 列出目前工作階段中的執行，而不是已安裝角色的目錄。後續呼叫省略 `session` 會啟動全新的代理。接續仍在執行的 tap 會回傳忙碌錯誤。

比對需要本機嵌入模型已準備好，如果模型失敗，`run` 會回傳錯誤。模糊的提示詞可能比對不到任何代理。`capability` 動作則不同：它會啟用你的提示詞需要的工具，永遠不會啟動代理。如果什麼都沒比對到，它回傳空清單而不是錯誤：

```json
{"action": "capability", "prompt": "I need to search the project's source code."}
```

## 為單一工作階段建立專家代理

```json
{"action":"create","name":"summary","description":"Summarize supplied notes","system":"Return three bullets grounded in the notes.","tools":[]}
```

`create` 回傳 `<namespace>:<name>` 形式的標籤。基礎 tap 角色在自己的命名空間中建立；本機設定中的角色在 `personal` 命名空間中建立。變體、副本和唯讀執行不能建立角色。

用 `{"action":"run","role":"RETURNED_TAG","prompt":"Summarize these notes: …"}` 執行回傳的標籤。這個角色只屬於建立它的工作階段。省略工具表示沒有工具。`tools` 指定建立者目前可呼叫的工具；orchestration、runtime 和本機伺服器的工具，以及 `code`、`search_tools`、`context` 不能授予。選用的 `model` 覆寫模型。在同一工作階段中以相同名稱再次建立會取代定義。

個人 tap 是 Octomind 擁有的本機資料夾，位於 `<data dir>/personal-tap/`。它不是 Git clone，也永遠不會從 Git 更新。已儲存的角色放在其中的 `agents/<namespace>/<name>.toml`。

要讓角色在之後的工作階段保留，請存到個人 tap。不會顯示核准提示：`{"action":"persist","role":"RETURNED_TAG"}`。之後的工作階段能找到已儲存的角色：`run` 可以比對到它，`role` 可以指名它。再次儲存會覆寫先前的版本。當其他 tap 提供該標籤時會拒絕。

已儲存的角色保有建立時固定的工具清單。要變更它的提示詞或工具，請用相同名稱重新建立，再次 persist。已存在於個人 tap 的名稱可以重新建立；在再次儲存之前會使用工作階段中的版本。

要刪除已儲存的角色，請用 `{"action":"unpersist","role":"RETURNED_TAG"}`。只能刪除自己命名空間中的角色。

工作目錄和唯讀模式屬於執行，而不屬於定義。

## 另請參閱

- [mcp 工具](../usage/07-mcp-tools.zh-tw.md)
- [Tap 系統](../integration/04-tap-system.zh-tw.md)
- [角色](../usage/06-roles.zh-tw.md)
- [自訂開發工作流程](03-custom-development-workflow.zh-tw.md)
- [事件驅動的 webhook](02-event-driven-agent.zh-tw.md)