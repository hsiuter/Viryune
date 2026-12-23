!include "WinVer.nsh"

; Let a running copy quit by itself. Killing it would leave the relay device muted.
!macro VIRYUNE_SHUTDOWN
  ${If} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
    ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --shutdown'
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREINSTALL
  ${IfNot} ${AtLeastBuild} 22000
    MessageBox MB_OK|MB_ICONSTOP "Viryune 需要 Windows 11。" /SD IDOK
    Abort
  ${EndIf}
  !insertmacro VIRYUNE_SHUTDOWN
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro VIRYUNE_SHUTDOWN
!macroend

; Settings survive unless the user ticks "delete application data".
; Only files written by Viryune are removed, never the whole folder blindly.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    SetShellVarContext current
    Delete "$LOCALAPPDATA\Viryune\profiles.toml"
    Delete "$LOCALAPPDATA\Viryune\profiles.invalid-*.toml"
    Delete "$LOCALAPPDATA\Viryune\settings.toml"
    Delete "$LOCALAPPDATA\Viryune\muted\*.txt"
    RMDir "$LOCALAPPDATA\Viryune\muted"
    RMDir "$LOCALAPPDATA\Viryune"
  ${EndIf}
!macroend
