// **Répond oui à la question que Glucose pose par le système**, d'un vrai clic : `swift oui.swift`. Tant qu'il n'a pas de fenêtre,
// macOS la montre à sa place, par un programme à lui (lu sur la capture du 28/12) : c'est la fenêtre de ce programme qu'on cherche. Le
// bouton de droite, celui d'un oui, est à mi-hauteur de la dernière rangée. Un code d'échec : pas de question, et ce qu'il y a à l'écran.
import CoreGraphics
import Foundation
let toutes = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
let fenetres = toutes.compactMap { f -> (String, CGRect)? in
  guard let b = f[kCGWindowBounds as String], let r = CGRect(dictionaryRepresentation: b as! CFDictionary) else { return nil }
  return (f[kCGWindowOwnerName as String] as? String ?? "?", r)
}
let questions = fenetres.filter { $0.0 == "UserNotificationCenter" && $0.1.width > 200 && $0.1.height > 150 }.map { $0.1 }
guard questions.count == 1, let f = questions.first else {
  print("\(questions.count) question(s) à l'écran, une attendue ; les fenêtres : \(fenetres)"); exit(1)
}
let p = CGPoint(x: f.minX + f.width * 0.73, y: f.maxY - 29)
print("la question est en \(f), le clic en \(p)")
for sorte in [CGEventType.mouseMoved, .leftMouseDown, .leftMouseUp] {
  let e = CGEvent(mouseEventSource: CGEventSource(stateID: .hidSystemState), mouseType: sorte, mouseCursorPosition: p, mouseButton: .left)!
  if sorte != .mouseMoved { e.setIntegerValueField(.mouseEventClickState, value: 1) }
  e.post(tap: .cghidEventTap); usleep(200000)
}
