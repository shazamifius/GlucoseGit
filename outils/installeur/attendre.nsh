; Attendre que plus personne ne tienne un fichier (fiche 48), inclus par glucose.nsi.
;
; Un Glucose encore ouvert tient son glucose.exe : l'updater de Tauri lance l'installeur puis
; quitte sans dire son numéro, celui de Glucose Rust fait de même, et quelqu'un peut installer à
; la main Glucose ouvert. On demande au Gestionnaire de redémarrage de Windows si quelqu'un tient
; ces fichiers, jusqu'à ce qu'il réponde non ; rien n'est fermé de force : un Glucose ouvert à la
; main peut porter du travail. (L'installeur de Tauri, lui, les tue : tauri-bundler,
; nsis/utils.nsh, CheckIfAppIsRunning.)
;
; C'est le fichier libre qu'on attend, jamais la fin de celui qui le tient : l'explorateur, qui
; en lit l'icône un instant, ne finit pas, et l'installation l'attendait sans fin.
;
; Sans Gestionnaire de redémarrage, rien n'est attendu : un fichier encore tenu se dit alors par
; la question habituelle de NSIS, « Réessayer ».
;
; Utilise $0 à $3, $6 et $R0.

!include LogicLib.nsh
!include Win\RestartManager.nsh

!macro AttendreCeuxQuiTiennent premier second
  !insertmacro RestartManager_StartSession $R0
  ${If} $R0 != ""
    !insertmacro RestartManager_RegisterFile $R0 "${premier}"
    !insertmacro RestartManager_RegisterFile $R0 "${second}"
    StrCpy $6 0
    ${Do}
      ; Un appel sans tableau : ERROR_MORE_DATA (234) tant que quelqu'un en tient un.
      System::Call 'RSTRTMGR::RmGetList(i R0, *i .r1, *i 0 r2, p 0, *i .r3) i .r0'
      ${If} $0 <> 234
        ${ExitDo}
      ${EndIf}
      ${If} $6 = 0
        DetailPrint "Glucose est encore ouvert : l'installation reprend dès qu'il est fermé."
        StrCpy $6 1
      ${EndIf}
      Sleep 200
    ${Loop}
    !insertmacro RestartManager_EndSession $R0
  ${EndIf}
!macroend
