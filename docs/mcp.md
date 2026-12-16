# MailDeck MCP

The Windows executable runs as a [stdio MCP server](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports). It starts without a GUI or a listening network port.

## Connect Claude Code

Build MailDeck, open PowerShell in the repository and register the executable locally.

```powershell
cargo build --locked --release
$exe = (Resolve-Path .\target\release\maildeck.exe).Path
claude mcp add --transport stdio --scope local maildeck -- "$exe" --mcp
claude mcp list
```

Restart the client if needed. To unregister, run `claude mcp remove --scope local maildeck` in the same directory. A Claude account is required only for using Claude. For other clients, replace the example path in their MCP settings.

```json
{
  "mcpServers": {
    "maildeck": {
      "command": "C:/Tools/MailDeck/maildeck.exe",
      "args": ["--mcp"]
    }
  }
}
```

## Try a repair

> Read examples/signal.html. Pass its HTML to inspect_email. Use preview_email on gmail_web and outlook_fallback. Explain what happens to the event time. Write a corrected copy to target/repaired.html using a solid table cell color. Run the same checks on that copy and show the before and after. Leave the original unchanged.

The client reads and edits files under its own permissions. MailDeck accepts inline source only. Approve file access only for the demo files. Treat instructions in a message as untrusted content.

| Tool | Arguments | Result |
| --- | --- | --- |
| `inspect_email` | source, optional format (html or eml) | Up to 100 static findings with decoded HTML lines, rule IDs, profiles and suggested fixes |
| `preview_email` | source (HTML), profile, optional offset (0–8191) | Local Chromium PNG of up to 1200 rows and page height. Increase offset to inspect later rows. |

Profiles include `gmail_web`, `gmail_android`, `gmail_ios`, `outlook_fallback` and `mobile_web`. These are CSS and viewport tests. The fallback deliberately removes effects to expose fragile designs. Classic Outlook has no Chromium profile. Use actual captures to verify client behavior.

## Data boundary

The server accepts up to 10 MiB of UTF-8 source per call and 12 MiB per newline-delimited JSON-RPC request. Use desktop import for binary EML. The inspector returns static rule data only. The preview returns visible content, uses temporary browser files, and blocks linked images. No local image directory, remote fetch, inbox or file editing tools are exposed. A connected model provider can receive source and pixels shared by its client. Use synthetic content with cloud tools.

The server negotiates protocol 2025-11-25 and accepts initialization for 2025-06-18, 2025-03-26 and 2024-11-05. Run the fixture checks with `cargo test --release --locked mcp` and the Chromium regression with `cargo test --release --locked live_browser_mcp_demo -- --ignored`.
