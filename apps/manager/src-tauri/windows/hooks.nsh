; Desktop right-click entry (Windows 11 lists it under "Show more options"), removed on uninstall
; together with the start-at-login value the manager writes.
!macro NSIS_HOOK_POSTINSTALL
  WriteRegStr HKCU "Software\Classes\DesktopBackground\Shell\AsciiWall" "" "ASCII Wall manager"
  WriteRegStr HKCU "Software\Classes\DesktopBackground\Shell\AsciiWall" "Icon" '"$INSTDIR\ascii-wall-manager.exe",0'
  WriteRegStr HKCU "Software\Classes\DesktopBackground\Shell\AsciiWall" "Position" "Bottom"
  WriteRegStr HKCU "Software\Classes\DesktopBackground\Shell\AsciiWall\command" "" '"$INSTDIR\ascii-wall-manager.exe"'
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ; Stop both programs so their files can be removed.
  nsExec::Exec 'taskkill /f /im ascii-wall-manager.exe'
  nsExec::Exec 'taskkill /f /im ascii-wall.exe'
  DeleteRegKey HKCU "Software\Classes\DesktopBackground\Shell\AsciiWall"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "ASCII Wall"
!macroend
