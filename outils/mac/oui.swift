// **Répond oui à la question que Glucose pose par le système**, d'un vrai clic : `swift oui.swift`. Tant qu'il n'a pas de fenêtre,
// macOS la montre à sa place, par un programme à lui (lu sur la capture du 28/12) : c'est la fenêtre de ce programme qu'on cherche. Le
// bouton de droite, celui d'un oui, est à mi-hauteur de la dernière rangée. Un code d'échec : pas de question en quatre minutes, et ce qu'il y a à l'écran.
import CoreGraphics
import Foundation
func aLEcran() -> [(String, CGRect)] {
  let toutes = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
  return toutes.compactMap { f in
    guard let b = f[kCGWindowBounds as String], let r = CGRect(dictionaryRepresentation: b as! CFDictionary) else { return nil }
    return (f[kCGWindowOwnerName as String] as? String ?? "?", r)
  }
}
func lesQuestions() -> [CGRect] {
  aLEcran().filter { $0.0 == "UserNotificationCenter" && $0.1.width > 200 && $0.1.height > 150 }.map { $0.1 }
}
// Elle ne vient qu'une fois la version suivante connue : le 28/12, quinze secondes après l'ouverture, elle n'était pas encore là ; sur le Mac Intel
// de macOS 26, une minute et demie non plus, la version suivante pourtant lue dès la première seconde.
let debut = Date()
while lesQuestions().isEmpty && Date().timeIntervalSince(debut) < 240 { usleep(500000) }
sleep(1)
let questions = lesQuestions()
guard questions.count == 1, let f = questions.first else {
  print("\(questions.count) question(s) à l'écran, une attendue ; les fenêtres : \(aLEcran())"); exit(1)
}
print("elle est venue après \(Int(Date().timeIntervalSince(debut))) s d'attente")
let p = CGPoint(x: f.minX + f.width * 0.73, y: f.maxY - 29)
print("la question est en \(f), le clic en \(p)")
for sorte in [CGEventType.mouseMoved, .leftMouseDown, .leftMouseUp] {
  let e = CGEvent(mouseEventSource: CGEventSource(stateID: .hidSystemState), mouseType: sorte, mouseCursorPosition: p, mouseButton: .left)!
  if sorte != .mouseMoved { e.setIntegerValueField(.mouseEventClickState, value: 1) }
  e.post(tap: .cghidEventTap); usleep(200000)
}
