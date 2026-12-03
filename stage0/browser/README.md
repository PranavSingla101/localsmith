# Browser probe (Stage 0.7)

Checks against BrowserOS neo's MCP server (`127.0.0.1:9010/mcp`). It needs neo running and no model.

    python3 list_tools.py [OUT]         # connect and save the tool list (reads only)
    python3 browser_test.py [OUT]       # own tabs, redirects, password fields and button names
    python3 followup_test.py [OUT]      # a script redirect after the reply, page id reuse, secret fields after filling

`mcp.py` is a small MCP client over HTTP with no library, a model of `browser.rs`. `pages.py` serves the test pages on `127.0.0.1`; `localhost` at the same port stands in for another site. The tests open and close their own tabs only. On your tabs they run one search that can't match, and never print or save their addresses or titles. Result: [browser1](../results/browser1/README.md).
