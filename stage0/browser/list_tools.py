"""Step 1 of 0.7: connect to neo and list its tools and their details. Reads only."""
import hashlib, json, pathlib, sys
sys.dont_write_bytecode = True
from mcp import Mcp

out = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else '../results/browser1')
out.mkdir(parents=True, exist_ok=True)
m = Mcp()
info = m.open()
tools = m.tools()
(out / 'server.json').write_text(json.dumps(info, indent=2))
(out / 'tools.json').write_text(json.dumps(tools, indent=2))
print(f"server: {info.get('serverInfo')} protocol {info.get('protocolVersion')}; {len(tools)} tools")
for t in tools:
    d = json.dumps({k: t.get(k) for k in ('description', 'inputSchema')}, sort_keys=True)
    props = list((t.get('inputSchema') or {}).get('properties', {}))
    print(f"- {t['name']} [{hashlib.sha256(d.encode()).hexdigest()[:10]}] args {props}: {(t.get('description') or '').splitlines()[0][:110]}")
