from pathlib import Path

p = Path(r"C:\mfbuild\src\ui\cyber-deck.slint")
t = p.read_text(encoding="utf-8")

wrong = """                    Rectangle {
                        height: Theme.anime ? 30px : 42px;
                        vertical-stretch: 0;
                        CutButton {
                            y: Theme.anime ? -8px : 0px;
                            width: 100%;
                            tint: Theme.anime ? #fcee0a : #ff003c;
                            text: root.muted ? "● FLATLINE // SILENCIADO" : (root.running ? "● FLATLINE // MIC LIVE" : "○ FLATLINE // EN ESPERA");
                            name: root.muted ? "Reactivar micrófono" : "Silenciar micrófono";
                            clicked => { root.toggle-mute(); }
                        }
                    }"""
original_test = """                    CutButton {
                        skew: Theme.anime;
                        tint: Theme.anime ? #fcee0a : #ff003c;
                        text: "TEST CYBERPSYCHOSIS"; name: "Probar aviso de saturación";
                        clicked => { root.test-warning(); }
                    }"""
assert wrong in t
t = t.replace(wrong, original_test, 1)

flatline = """                    CutButton {                        
                        y: Theme.anime ? -18px : 0px;
                        tint: Theme.anime ? #fcee0a : #ff003c;
                        text: root.muted ? "● FLATLINE // SILENCIADO" : (root.running ? "● FLATLINE // MIC LIVE" : "○ FLATLINE // EN ESPERA");
                        name: root.muted ? "Reactivar micrófono" : "Silenciar micrófono";
                        clicked => { root.toggle-mute(); }
                    }"""
wrapper = """                    Rectangle {
                        height: Theme.anime ? 30px : 42px;
                        vertical-stretch: 0;
                        CutButton {
                            y: Theme.anime ? -8px : 0px;
                            width: 100%;
                            tint: Theme.anime ? #fcee0a : #ff003c;
                            text: root.muted ? "● FLATLINE // SILENCIADO" : (root.running ? "● FLATLINE // MIC LIVE" : "○ FLATLINE // EN ESPERA");
                            name: root.muted ? "Reactivar micrófono" : "Silenciar micrófono";
                            clicked => { root.toggle-mute(); }
                        }
                    }"""
assert flatline in t
t = t.replace(flatline, wrapper, 1)
p.write_text(t, encoding="utf-8")
print("fixed")
