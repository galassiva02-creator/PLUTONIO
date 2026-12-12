; Plutonio 1.5.0 (D-61, blueprint §3.2): quando si disinstalla Plutonio si toglie anche il plugin generato
; `plutonio-hooks`, altrimenti ogni hook di Claude Code darebbe «failed to start» senza plutonio-hook.exe.
; Solo il comando ufficiale `claude plugin uninstall`; mai durante un aggiornamento (/UPDATE).
; Macro verificate il 2026-12-12 in tauri-apps/tauri crates/tauri-bundler/src/bundle/windows/nsis/installer.nsi.
!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
    ${If} ${FileExists} "$PROFILE\.local\bin\claude.exe"
      nsExec::Exec '"$PROFILE\.local\bin\claude.exe" plugin uninstall plutonio-hooks@plutonio-local --scope user'
      Pop $0
    ${EndIf}
  ${EndIf}
!macroend
