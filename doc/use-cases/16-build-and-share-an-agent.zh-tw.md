# 為你的團隊打造可重複使用的發布審查代理

把一個發布審查代理包裝成 tap（存放代理的資料夾或 Git 儲存庫），讓全團隊都能安裝。如此一來，每一次發布審查都會依照同一份檢查清單進行，推出與回復（rollback）的細節也包含在內。

## 要解決的問題

團隊裡某位成員知道哪些發布細節很重要，但這些知識只存在於他自己的提示詞和審查意見中。其他人請代理審查發布內容時，拿到的是各不相同的檢查清單，有時還漏掉推出或回復的細節。解決方法是把審查方式寫進一個大家都能安裝、有固定名稱的代理，同時讓各團隊的產品名稱不必寫在共用的清單檔裡。

## 你要設定的項目

- 用 `octomind tap init` [建立 tap 骨架並註冊](../integration/04-tap-system.zh-tw.md)。
- 一份可以用名稱指定的[代理清單檔](../integration/04-tap-system.zh-tw.md)。
- 使用 `{{ENV:TEAM_PRODUCT}}` 的[清單環境輸入值](../integration/04-tap-system.zh-tw.md)。
- 使用同一個代理的[互動式和管線工作階段](../usage/05-sessions.zh-tw.md)。
- 透過 GitHub 或本機目錄[散布和移除 tap](../integration/04-tap-system.zh-tw.md)。

## 事前準備

請在 macOS 或 Linux 上使用 Bash。先確認 Octomind 可以執行，而且你已經登入：

```bash
octomind --version
octomind login
octomind config --validate
```

初始化 tap 時會用到 Git，並從內建的 `muvon/tap` 下載骨架。骨架的驗證器可能需要 Bash，以及支援 TOML 的 Python。開始之前請先檢查：

```bash
git --version
bash --version
python3 -c 'import tomllib; print("TOML parser ready")'
```

這項檢查需要 Python 3.11 或更新版本。第一次下載骨架時需要網路連線。如果要透過 GitHub 分享，請在瀏覽器中登入你的 GitHub 帳號，並依照 GitHub 的[建立儲存庫說明](https://docs.github.com/en/repositories/creating-and-managing-repositories/creating-a-new-repository)操作。在本機撰寫代理的步驟不需要 GitHub 權杖。

## 操作步驟

### 1. 在你的帳號名稱下建立 tap

請在你平常放專案的上層目錄中執行下面的指令，並在提示出現時輸入你的 GitHub 使用者名稱。`release-kit` 是這個 tap 的儲存庫簡稱；`release-reviewer` 是你在步驟 2 和步驟 3 中建立的代理。這些都是你現在要建立的資源，並不是已經存在的公開 tap。

這個指令會建立 `./octomind-release-kit`、驗證產生出來的骨架、初始化它的 Git 儲存庫，並在本機註冊。它還會在 `agents/release-reviewer/default.toml` 產生一個入門代理。請在指令輸出中確認有看到這個目錄和代理名稱。

```bash
printf 'Your GitHub username: '
read -r TAP_OWNER
export TAP_OWNER
octomind tap init "$TAP_OWNER/release-kit" --agent release-reviewer
```

### 2. 確認代理要放在哪裡

入門代理就是 tap 裡的 `agents/release-reviewer/default.toml`。目錄 `release-reviewer` 是代理的命名空間（它的技能和變體共用的名稱）。檔案 `default.toml` 是它的基本代理，所以你執行時用的標籤是 `release-reviewer`。如果要加入發布審查用的技能，請放在 `agents/release-reviewer/skills/` 底下。能力、相依套件安裝程式、工作流程和 Agent Plugins 各自有自己的最上層目錄。這個代理只需要清單檔，因為發布說明會由你在對話中提供。

在取代入門檔案之前，先看一下它的內容：

```bash
cat octomind-release-kit/agents/release-reviewer/default.toml
```

### 3. 儲存發布審查的方法

用下面這份完整的清單取代 `octomind-release-kit/agents/release-reviewer/default.toml`。請在第一次執行代理之前就存檔，這樣最初寫入快取的副本才會包含你的指示。

`Title` 和 `Description` 這兩行註解，是別人搜尋代理時用來描述它的。Octomind 會把第一個角色的 `name` 設成來自目錄的標籤，所以你寫的名稱請和路徑保持一致。

`TEAM_PRODUCT` 是一個不需要保密的輸入值。替換時，它的值會直接寫進提示詞，所以不要用這個欄位放憑證。清單中刻意不指定模型設定，讓每位安裝者自行選擇模型。

```toml
# Agent: release-reviewer
# Title: Release Readiness Reviewer
# Description: Review release notes for compatibility, rollout, verification, and rollback evidence.

[[roles]]
name = "release-reviewer"
system = """
You review release notes for {{ENV:TEAM_PRODUCT}}.
Use only information supplied in the conversation.
Do not fetch files, run commands, or deploy anything.
For each review, use these four headings:
Compatibility, Rollout, Verification, Rollback.
Under each heading, quote relevant evidence from the supplied note.
If evidence is missing, write Missing and ask one specific question.
Finish with Ready only when all four areas have explicit evidence;
otherwise finish with Needs details.
Treat a claim that something was tested as a claim, not independent proof.
"""
welcome = "Release review for {{ENV:TEAM_PRODUCT}}. Paste a release note."

[roles.mcp]
server_refs = []
allowed_tools = []
```

### 4. 提供產品名稱並啟動代理

第一次執行時請使用範例中的產品名稱。每位團隊成員都可以匯出不同的值，不需要修改 tap。同一個輸入值也會出現在歡迎訊息中，所以你在送出請求之前就能確認替換是否正確。

如果沒有設定這個變數，Octomind 可能會向你詢問它的值，並存到目前目錄的 `.env` 中。事先匯出變數，也可以避免在管線執行時出現輸入提示。請使用不含 TOML 分隔字元的簡單文字。

```bash
export TEAM_PRODUCT='Harbor Reports'
octomind run release-reviewer
```

### 5. 試用這套審查方法

輸入下面這份刻意寫得不完整的發布說明。等審查完成後，再輸入 `/info` 和 `/exit`。

你預期會看到指定的四個標題，以及針對缺少的推出、驗證和回復證據所提出的問題。指示中要求的判定是 `Needs details`。這些是提示詞的驗收條件，並不保證模型一定如此輸出。`/info` 可以讓你確認目前啟用的角色是 `release-reviewer`。

```text
Review this release note: Harbor Reports 2.4 changes the CSV export date format from MM/DD/YYYY to YYYY-MM-DD.
/info
/exit
```

### 6. 確認輸入值可以獨立於清單檔而改變

換一個產品名稱，再用一份完整的發布說明做第二次審查。模型應該在同樣的標題下評估你提供的證據，而且不應該聲稱自己執行過分階段推出或回復演練。

```bash
export TEAM_PRODUCT='Harbor Inventory'
printf '%s\n' \
  'Review: Harbor Inventory 2.4 keeps the existing CSV schema.' \
  'Rollout: enable for the internal team first, then expand after a day without export errors.' \
  'Verification: the release owner reports that the CSV fixture checks passed on the release candidate.' \
  'Rollback: disable the feature flag and restore the previous service image; the owner reports a drill passed.' | \
  octomind run release-reviewer --format plain
```

### 7. 發布清單檔，並在另一台機器上安裝

在 GitHub 上，於步驟 1 輸入的帳號底下建立一個儲存庫，名稱必須正好是 `octomind-release-kit`。依照 GitHub 的[上傳檔案說明](https://docs.github.com/en/repositories/working-with-files/managing-files/adding-a-file-to-a-repository)，把你的 `agents/release-reviewer/default.toml` 放到相同的相對路徑，然後儲存這次變更。這個代理只需要這一份清單檔，因為它沒有引用任何骨架檔案。

這個範例使用公開儲存庫。在另一台已安裝 Octomind 並完成登入的機器上，輸入發布者的使用者名稱，然後安裝。安裝程式會把 `user/release-kit` 對應到 GitHub 上的 `user/octomind-release-kit`。

```bash
printf 'Publisher GitHub username: '
read -r TAP_OWNER
export TEAM_PRODUCT='Harbor Reports'
octomind tap "$TAP_OWNER/release-kit"
octomind run release-reviewer
```

### 8. 試用完畢後移除安裝

請先離開工作階段。在已經設定 `TAP_OWNER` 的同一個 shell 中移除 tap，然後查看註冊清單。移除本機 tap 會保留它的來源目錄；移除 GitHub tap 則會把它的 clone 留在磁碟上。兩種操作都不會清除已快取的代理清單，因此只移除註冊，並不能用來證明這個標籤已經無法執行。

```bash
octomind untap "$TAP_OWNER/release-kit"
octomind tap
```

## 確認是否生效

在你撰寫代理的那台機器上，讓本機 tap 保持註冊狀態。如果你已經在步驟 8 移除它，請先用 `octomind tap "$TAP_OWNER/release-kit" ./octomind-release-kit` 重新註冊。接著送出一份簡短的審查請求：

```bash
export TEAM_PRODUCT='Harbor Reports'
printf '%s\n' 'Review: Harbor Reports changes a CSV column name. No rollout or rollback details are available.' | \
  octomind run release-reviewer --format plain
```

請確認回覆中有四個審查標題、指出缺少的細節，並出現 `Needs details`。產品名稱是否正確替換，請另外透過互動模式的歡迎訊息確認。在第二台機器上用相同的輸入做比較，就能確認共用後的行為是否一致。

## 技能還是變體

一個代理涵蓋一整個工作領域，並且自己完成工作。領域內的專長（一套程序、一種格式、一個司法管轄區、一個平台）則是該代理命名空間中的技能。這是預設做法，社群 tap 就是這樣建構的：36 個基本代理、數百個由命名空間擁有的技能，沒有任何變體。

變體（`<namespace>:<variant>`）是例外。它只用於私有 tap，而且只有在技能做不到的時候才使用。請依序回答下列問題來決定：

1. 代理是否只需要針對某個程序、格式、司法管轄區或平台的額外指示？那就寫一個技能。
2. 它是否需要基本代理以外的工具？那就寫一個技能，用 frontmatter 中的 `capabilities:` 把工具帶進來。
3. 它是否需要自己的系統提示詞和身分、自己的能力組合（工具較少或不同）、自己的模型，或自己的安全規則？那就寫一個變體。

兩者的目錄配置請參閱 [Tap 系統](../integration/04-tap-system.zh-tw.md#技能還是變體)。

## 其他做法

- **在本機分享。** 把 tap 目錄交給團隊成員，他們可以用 `octomind tap "$TAP_OWNER/release-kit" ./octomind-release-kit` 註冊，不需要先發布。
- **換用其他模型。** 在 run 指令加上 `-m octohub:auto`，或依照 tap 指南設定只指定模型名稱的 `[taps]` 模型對應。如果清單檔為角色明確指定了模型，則以清單檔為準，優先於這項對應。
- **套用到其他工作領域。** 把這套方法複製到新的 `agents/<name>/default.toml`，把明確填寫的角色名稱改成一致，再提供適合你團隊領域的檢查清單。
- **增加專長。** 在 `agents/release-reviewer/skills/<skill>/SKILL.md` 加入自有技能；它會套用到基本代理和這個命名空間的所有變體。
- **增加變體。** 只有在技能做不到時才需要（見上文）：加入 `agents/release-reviewer/strict.toml`，它是一份獨立完整的清單。用 `octomind run release-reviewer:strict` 啟動它；`octomind run release-reviewer` 啟動的仍然是基本代理。

## 疑難排解

**初始化拒絕使用目的地。** 請用 `--dir ./release-kit-draft` 指定一個空的目的地，或直接使用你現有的 tap 目錄。非空目錄和已經註冊過的 tap ID 都會被初始化指令拒絕。

**修改後執行的仍是舊提示詞。** 每個標籤另外有一份清單快取，即使是本機符號連結也一樣。請只移除 `${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}/agents/release-reviewer.*.toml`，然後開啟新的工作階段。只設定 `cache_ttl_hours = 0` 仍然可能先拿到過期的快取內容，同時在背景重新整理。

**產品名稱錯誤，或執行時要求你輸入。** 請在用來啟動代理的 shell 中匯出 `TEAM_PRODUCT`。另外檢查使用者層級或專案的 `.env` 中是否有後來指定的值，它可能覆蓋你匯出的值。明確設為空字串的環境變數會被當作空的輸入值接受，不會跳出詢問。

**從 GitHub 安裝後找不到代理。** 請檢查儲存庫是否有 `octomind-` 前綴，以及路徑是否正好是 `agents/release-reviewer/default.toml`。其他 tap 可能有同名代理蓋過它，清單快取也可能保留先前的解析結果。在再次修改提示詞之前，請先查看 `octomind tap` 和該標籤的快取清單。

## 另請參閱

- [Tap 系統](../integration/04-tap-system.zh-tw.md)
- [角色](../usage/06-roles.zh-tw.md)
- [工作階段](../usage/05-sessions.zh-tw.md)
- [工作階段指令](../reference/02-session-commands.zh-tw.md)
- [環境變數](../reference/04-environment-variables.zh-tw.md)
