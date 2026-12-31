; Al desinstalar, las carpetas vuelven al Explorador. Si se quedaran apuntando a un programa que ya no
; está, Windows no podría abrir ninguna. Se hace aquí y no llamando a refile.exe, que podría faltar.
!macro REFILE_DEVOLVER RUTA ORDEN
  ReadRegStr $0 HKCU "Software\Classes\${RUTA}\command" ""
  ${If} $0 == '"$INSTDIR\refile.exe" "${ORDEN}"'
    DeleteRegKey HKCU "Software\Classes\${RUTA}"
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ; Al actualizar también pasa por aquí: entonces no hay que quitar nada.
  ${If} $UpdateMode <> 1
    !insertmacro REFILE_DEVOLVER "Folder\shell\open" "%1"
    !insertmacro REFILE_DEVOLVER "Folder\shell\explore" "%1"
    !insertmacro REFILE_DEVOLVER "CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}\shell\opennewwindow" "shell:MyComputerFolder"
    !insertmacro REFILE_DEVOLVER "CLSID\{645FF040-5081-101B-9F08-00AA002F954E}\shell\open" "shell:RecycleBinFolder"
    !insertmacro REFILE_DEVOLVER "CLSID\{20D04FE0-3AEA-1069-A2D8-08002B30309D}\shell\open" "shell:MyComputerFolder"
    !insertmacro REFILE_DEVOLVER "Directory\shell\ReFile" "%V"
    !insertmacro REFILE_DEVOLVER "Drive\shell\ReFile" "%V"
    !insertmacro REFILE_DEVOLVER "Directory\Background\shell\ReFile" "%V"
    DeleteRegKey /ifempty HKCU "Software\Classes\Folder\shell"
    DeleteRegKey /ifempty HKCU "Software\Classes\Folder"
    System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
  ${EndIf}
!macroend
