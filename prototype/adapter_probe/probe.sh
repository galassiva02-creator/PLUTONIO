#!/usr/bin/env bash
# Verifica pratica dei comandi ufficiali `claude plugin` in un profilo ISOLATO (Fase 0, ADR-005).
# Non tocca il profilo reale: usa CLAUDE_CONFIG_DIR su una cartella temporanea e lo dimostra
# confrontando un'impronta di ~/.claude prima e dopo.
# Uso: bash probe.sh   (richiede il comando `claude` nel PATH)
set -u
W=$(mktemp -d)
mkdir -p "$W/profile" "$W/market/.claude-plugin" "$W/market/plugins/plutonio-demo/.claude-plugin" "$W/market/plugins/plutonio-demo/skills/project-review"
cat > "$W/market/.claude-plugin/marketplace.json" <<'J'
{"name":"plutonio-local","owner":{"name":"Plutonio"},"plugins":[{"name":"plutonio-demo","source":"./plugins/plutonio-demo","description":"Plugin di prova generato da Plutonio"}]}
J
cat > "$W/market/plugins/plutonio-demo/.claude-plugin/plugin.json" <<'J'
{"name":"plutonio-demo","version":"0.1.0","description":"Plugin di prova generato da Plutonio"}
J
cat > "$W/market/plugins/plutonio-demo/skills/project-review/SKILL.md" <<'J'
---
description: Analizza un progetto software e propone una lista di miglioramenti. Da usare quando viene chiesta una revisione del progetto.
---

Leggi i file del progetto senza modificarli. Elenca i problemi trovati in ordine di importanza, poi i miglioramenti proposti.
J
fingerprint() { (ls -la "$HOME/.claude" 2>/dev/null; find "$HOME/.claude/plugins" -maxdepth 2 2>/dev/null | sort; sha256sum "$HOME/.claude/settings.json" "$HOME"/.claude/plugins/*.json 2>/dev/null) | sha256sum; }
BEFORE=$(fingerprint)
export CLAUDE_CONFIG_DIR="$W/profile"
PASS=0; FAIL=0
step() { # step <descrizione> <codice atteso> <testo atteso nell'output> -- comando...
  local desc=$1 want=$2 needle=$3; shift 4
  local out; out=$(timeout 120 "$@" 2>&1); local code=$?
  if [ "$code" = "$want" ] && printf '%s' "$out" | grep -qF -- "$needle"; then PASS=$((PASS+1)); echo "PASS  $desc"; else FAIL=$((FAIL+1)); echo "FAIL  $desc (exit $code)"; printf '%s\n' "$out" | head -8; fi
}
P=plutonio-demo@plutonio-local
echo "claude: $(claude --version)"
step "validate: plugin valido passa (exit 0)" 0 "skills: plutonio-demo:project-review" -- claude plugin validate "$W/market/plugins/plutonio-demo"
step "validate: marketplace valido passa" 0 "Validation passed" -- claude plugin validate "$W/market"
step "marketplace add da cartella locale" 0 "Successfully added marketplace: plutonio-local" -- claude plugin marketplace add "$W/market"
step "install --scope user" 0 "Successfully installed plugin" -- claude plugin install $P --scope user
step "list --json riporta il plugin abilitato, versione 0.1.0" 0 '"version": "0.1.0"' -- claude plugin list --json
step "settings.json contiene enabledPlugins" 0 "\"$P\": true" -- cat "$W/profile/settings.json"
step "details elenca la skill" 0 "Skills (1)  project-review" -- claude plugin details plutonio-demo
step "disable" 0 "Successfully disabled" -- claude plugin disable $P
step "list --json riporta enabled false" 0 '"enabled": false' -- claude plugin list --json
step "enable" 0 "Successfully enabled" -- claude plugin enable $P
sed -i 's/"0.1.0"/"0.2.0"/' "$W/market/plugins/plutonio-demo/.claude-plugin/plugin.json"
mkdir -p "$W/market/plugins/plutonio-demo/skills/second"
printf -- '---\ndescription: Seconda skill di prova.\n---\n\nProva.\n' > "$W/market/plugins/plutonio-demo/skills/second/SKILL.md"
step "update a 0.2.0" 0 "updated from 0.1.0 to 0.2.0" -- claude plugin update $P
step "details dopo update elenca 2 skill" 0 "Skills (2)" -- claude plugin details plutonio-demo
mkdir -p "$W/bad/.claude-plugin"; echo '{"name": "x", "version": 3,' > "$W/bad/.claude-plugin/plugin.json"
step "validate: JSON rotto fallisce (exit 1)" 1 "Validation failed" -- claude plugin validate "$W/bad"
echo '{"version":"1.0.0"}' > "$W/bad/.claude-plugin/plugin.json"
step "validate: manifest senza name fallisce (exit 1)" 1 "name:" -- claude plugin validate "$W/bad"
echo '{"name":"bad"}' > "$W/bad/.claude-plugin/plugin.json"; mkdir -p "$W/bad/hooks" "$W/bad/skills/x"
echo '{"hooks":{"NotAnEvent":[{"hooks":[{"type":"command"}]}]}}' > "$W/bad/hooks/hooks.json"
printf -- '---\ndescription: [unclosed\n---\nx\n' > "$W/bad/skills/x/SKILL.md"
step "validate: evento hook sconosciuto e' solo un avviso (exit 0)" 0 "unknown hook event" -- claude plugin validate "$W/bad"
step "uninstall" 0 "Successfully uninstalled" -- claude plugin uninstall $P --scope user
# Non si controlla "[]": alcune versioni di Claude Code (es. 2.1.332 su Windows) elencano anche plugin
# integrati "@builtin" in un profilo vuoto. Si verifica invece che il plugin di prova non ci sia piu'.
step "list --json non contiene piu' il plugin dopo uninstall" 0 "ASSENTE" -- bash -c "claude plugin list --json | grep -qF '$P' && echo PRESENTE || echo ASSENTE"
step "marketplace remove" 0 "Successfully removed marketplace" -- claude plugin marketplace remove plutonio-local
step "settings.json ripulito" 0 '"enabledPlugins": {}' -- cat "$W/profile/settings.json"
step "la cache conserva le versioni dopo uninstall (pulizia differita)" 0 "0.2.0" -- ls "$W/profile/plugins/cache/plutonio-local/plutonio-demo"
AFTER=$(fingerprint)
if [ "$BEFORE" = "$AFTER" ]; then PASS=$((PASS+1)); echo "PASS  profilo reale (~/.claude) invariato"; else FAIL=$((FAIL+1)); echo "FAIL  profilo reale modificato"; fi
rm -rf "$W"
echo; echo "$PASS superati, $FAIL falliti"
[ "$FAIL" = 0 ]
