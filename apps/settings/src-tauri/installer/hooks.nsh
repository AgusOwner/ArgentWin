; The dock (norbanner.exe) is a bundled sidecar, not the Tauri main binary, so the
; installer stops and starts it itself.

; The animated window (apps/splash) shown instead of the installer's own. It
; follows this window's progress bar, and brings this window back if the
; install fails. Silent installs show neither.
!define NORBANNER_SPLASH "${__FILEDIR__}\..\binaries\norbanner-splash.exe"
!define MUI_CUSTOMFUNCTION_GUIINIT NorbannerShowSplash

Function NorbannerShowSplash
  InitPluginsDir
  File "/oname=$PLUGINSDIR\norbanner-splash.exe" "${NORBANNER_SPLASH}"
  ClearErrors
  Exec '"$PLUGINSDIR\norbanner-splash.exe" $HWNDPARENT'
  ${IfNot} ${Errors}
    ; There, but not to be seen, neither on the screen nor on the taskbar:
    ; layered (0x80000) at no opacity, and a tool window (0x80).
    System::Call 'user32::GetWindowLong(p $HWNDPARENT, i -20) i .r0'
    IntOp $0 $0 | 0x80080
    System::Call 'user32::SetWindowLong(p $HWNDPARENT, i -20, i r0)'
    System::Call 'user32::SetLayeredWindowAttributes(p $HWNDPARENT, i 0, i 0, i 2)'
  ${EndIf}
FunctionEnd

; The installer's window is gone: the animated one says goodbye, and its file
; can be deleted once it has.
Function .onGUIEnd
  StrCpy $0 0
  ${Do}
    FindWindow $1 "NorbannerSplash"
    ${If} $1 = 0
    ${OrIf} $0 >= 60
      ${Break}
    ${EndIf}
    Sleep 100
    IntOp $0 $0 + 1
  ${Loop}
  Sleep 150
FunctionEnd

; Quits the dock, gives the Windows taskbar back and waits for every
; norbanner.exe (dock and watchdog) to exit, so its file can be replaced.
!macro NORBANNER_STOP_DOCK
  ${If} ${FileExists} "$INSTDIR\norbanner.exe"
    ExecWait '"$INSTDIR\norbanner.exe" --restore'
    StrCpy $R8 0
    ${Do}
      nsis_tauri_utils::FindProcessCurrentUser "norbanner.exe"
      Pop $R9
      ${If} $R9 <> 0
        ${Break}
      ${EndIf}
      ${If} $R8 >= 50
        ; Still running after 5 s: force it, then restore the taskbar the
        ; killed watchdog can no longer restore.
        nsis_tauri_utils::KillProcessCurrentUser "norbanner.exe"
        Pop $R9
        Sleep 300
        ExecWait '"$INSTDIR\norbanner.exe" --restore'
        ${Break}
      ${EndIf}
      Sleep 100
      IntOp $R8 $R8 + 1
    ${Loop}
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro NORBANNER_STOP_DOCK
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ; Updates keep whatever the user chose in Settings.
  ${If} $UpdateMode <> 1
    ExecWait '"$INSTDIR\norbanner.exe" --autostart on'
  ${EndIf}
  ; Unelevated, even if the installer was run as administrator.
  nsis_tauri_utils::RunAsUser "$INSTDIR\norbanner.exe" ""
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro NORBANNER_STOP_DOCK
  ; Removes the logon task (and an older Run entry), which would otherwise
  ; keep pointing at the deleted norbanner.exe. Updates keep it.
  ${If} $UpdateMode <> 1
  ${AndIf} ${FileExists} "$INSTDIR\norbanner.exe"
    ExecWait '"$INSTDIR\norbanner.exe" --autostart off'
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    SetShellVarContext current
    ; The icon cache is always disposable.
    RmDir /r "$LOCALAPPDATA\Norbanner"
    ; Where Norbanner remembers that it starts with Windows.
    DeleteRegKey HKCU "Software\Norbanner"
    ${If} $DeleteAppDataCheckboxState = 1
      RmDir /r "$APPDATA\Norbanner"
    ${EndIf}
  ${EndIf}
!macroend
