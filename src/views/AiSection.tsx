// Settings → AI assistants: the on/off switch and copy-paste setup per app.
import { useEffect, useState } from "react";
import { Bot, ClipboardCopy } from "lucide-react";
import { api } from "../api";
import { useSettings, useToast } from "../context";
import { Button, Card, Segmented, Switch } from "../components/ui";

type Client = "claude" | "vscode" | "chatgpt" | "cli";

function setup(client: Client, command: string): { where: string; text: string } {
  const json = (o: unknown) => JSON.stringify(o, null, 2);
  switch (client) {
    case "claude":
      return {
        where: "Claude Desktop: Settings → Developer → Edit Config, add this to claude_desktop_config.json, then restart Claude. Cursor uses the same text in ~/.cursor/mcp.json.",
        text: json({ mcpServers: { rapport: { command, args: ["--mcp"] } } }),
      };
    case "vscode":
      return {
        where: "VS Code (Copilot agent mode): run “MCP: Open User Configuration” and add this to mcp.json.",
        text: json({ servers: { rapport: { type: "stdio", command, args: ["--mcp"] } } }),
      };
    case "chatgpt":
      return {
        where: "ChatGPT desktop: Settings → MCP servers → Add server → STDIO, with this command and argument. Or add it to ~/.codex/config.toml (shared with Codex).",
        text: `[mcp_servers.rapport]\ncommand = '${command}'\nargs = ['--mcp']\n`,
      };
    case "cli":
      return {
        where: "Claude Code, or any other assistant that runs a command: start this program with the argument --mcp.",
        text: `claude mcp add rapport -- "${command}" --mcp`,
      };
  }
}

function Row({ title, desc, children }: { title: string; desc: React.ReactNode; children?: React.ReactNode }) {
  return <div className="setting"><div className="text"><b>{title}</b><span>{desc}</span></div>{children}</div>;
}

export default function AiSection({ onSaved }: { onSaved: (patch: { ai_access: boolean }) => void }) {
  const { settings } = useSettings();
  const toast = useToast();
  const [command, setCommand] = useState("");
  const [client, setClient] = useState<Client>("claude");
  useEffect(() => { api.aiCommand().then(setCommand).catch(() => {}); }, []);
  const s = setup(client, command || "rapport");

  return (
    <Card title="AI assistants" icon={Bot}>
      <Row title="Allow AI assistants" desc="Lets Claude, ChatGPT, Copilot, Cursor and other assistants on this computer look people up and manage your vault through MCP (add, change, rename and, after asking you, delete), only while Rapport is open and unlocked. Nothing leaves this computer except what the assistant itself sends to its AI service.">
        <Switch label="Allow AI assistants" checked={settings.ai_access} onChange={(ai_access) => onSaved({ ai_access })} />
      </Row>
      {settings.ai_access && (
        <div className="ai-setup">
          <Segmented label="Assistant" value={client} onChange={setClient} options={[
            { value: "claude", label: "Claude & Cursor" }, { value: "vscode", label: "VS Code" },
            { value: "chatgpt", label: "ChatGPT & Codex" }, { value: "cli", label: "Other" },
          ]} />
          <p className="small muted">{s.where}</p>
          <pre className="mono ai-snippet">{s.text}</pre>
          <div className="row" style={{ justifyContent: "space-between", alignItems: "center", gap: 12 }}>
            <span className="small muted">Then try: “Add Ana from Payments to Rapport, she's the tech lead” or “Who should I ask about billing?”</span>
            <Button icon={ClipboardCopy} onClick={() => navigator.clipboard.writeText(s.text).then(() => toast("Copied")).catch(() => toast("Couldn't copy; select the text instead", "error"))}>Copy</Button>
          </div>
        </div>
      )}
    </Card>
  );
}
