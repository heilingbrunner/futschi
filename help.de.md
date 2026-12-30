# Futschi-Hilfe

Futschi zeigt die Fotos und Videos auf Ihrer Fujifilm-Kamera und lädt die ausgewählten herunter.
Auf der Kamera wird nie etwas geändert oder gelöscht.

## Kamera anschließen

1. Stellen Sie an der Kamera **VERBINDUNGS-EINSTELLUNG › VERBINDUNGSMODUS** auf **USB-KARTENLESER**.
2. Verbinden Sie die Kamera mit dem Computer und schalten Sie sie ein.
3. Der Punkt oben links wird grün, sobald die Karte gelesen ist.

Unter Windows braucht die Kamera zuerst einen anderen Treiber. Wie Sie ihn installieren, steht am Ende
dieser Seite unter „Windows lässt Futschi nicht an die Kamera“.

Kurz nach dem Einschalten der Kamera kann das Lesen einer vollen Karte ein bis zwei Minuten dauern.
Eine Karte, die Futschi schon kennt, erscheint sofort; Sie können sich also schon umsehen und
auswählen. Andernfalls erscheinen Fotos und ihre Vorschaubilder, während die Ordner gelesen werden;
zuvor kann die Kamera etwas Zeit brauchen, um einen Ordner aufzulisten. Herunterladen geht, sobald
die Karte gelesen ist.

## Auswählen

- **Klicken** wählt ein Foto aus, noch einmal klicken wählt es wieder ab.
- **Umschalt+Klick** wählt alles zwischen dem zuletzt angeklickten Foto und diesem aus.
- **Tag auswählen** wählt einen ganzen Tag aus.
- **Neue auswählen** wählt alles aus, was noch nicht im Zielordner ist.
- Der Filter oben zeigt **Alle**, nur **Neue**, nur **Fotos** oder nur **Videos**.

Ein Foto, das als RAW und JPEG aufgenommen wurde, ist eine Kachel mit der Marke RAW+JPEG. Ein grünes
Häkchen bedeutet, dass es schon im Zielordner ist.

## Herunterladen

1. Wählen Sie unten links den Ordner für Ihre Fotos.
2. Wählen Sie in den Einstellungen **RAW + JPEG**, nur **JPEG** oder nur **RAW**. Fotos, die es im
   gewählten Format nicht gibt, werden übersprungen; Videos sind immer dabei.
3. Wählen Sie in den Einstellungen, ob das älteste oder neueste Foto zuerst heruntergeladen wird.
4. Klicken Sie auf **Herunterladen**.

Vorhandene Dateien werden nie überschrieben. Hat ein anderes Foto denselben Namen, wird das neue mit
einer Nummer gespeichert, zum Beispiel `DSCF1234-1.JPG`. Wird das Herunterladen abgebrochen oder
schlägt es fehl, bleibt keine unvollständige Datei zurück. Was noch fehlt, bleibt ausgewählt, und
Sie können noch einmal auf **Herunterladen** klicken.

## Große Ansicht

Ein Doppelklick zeigt ein Foto groß. Das Mausrad vergrößert und verkleinert, Ziehen verschiebt den
Ausschnitt. Videos lassen sich herunterladen, aber hier nicht abspielen.

Klicken Sie ein Foto in der Übersicht oder der großen Ansicht mit der rechten Maustaste an, um
**Diashow vorwärts** oder **Diashow rückwärts** zu starten. Die Diashow folgt der Reihenfolge und dem
aktuellen Filter der Übersicht, überspringt Videos und hält nach dem letzten Foto an. Das Intervall
beginnt erst, wenn das große Foto geladen ist. Esc, das Schließen der großen Ansicht oder eine
Pfeiltaste beenden die Diashow.

## Tastatur

| Taste | In der Übersicht | In der großen Ansicht |
|---|---|---|
| Pfeiltasten | Von Foto zu Foto | Voriges, nächstes Foto |
| Eingabe | Auswählen oder abwählen | Auswählen oder abwählen |
| Leertaste | Große Ansicht öffnen | Schließen |
| Esc | Auswahl aufheben | Schließen |
| Strg+A | Alles auswählen | |
| Strg+D | Alles auswählen, was noch nicht heruntergeladen wurde | |
| Strg+, | Einstellungen | |
| F1 | Diese Hilfe | Diese Hilfe |

Auf dem Mac nehmen Sie Cmd statt Strg.

## Einstellungen

Das Zahnrad oben rechts öffnet die Einstellungen: helle oder dunkle Darstellung, die
Schriftgröße, Deutsch oder Englisch, die Dateiformate, ob beim Herunterladen das älteste oder neueste
Foto zuerst kommt und das Diashow-Intervall (3, 5, 10 oder 30 Sekunden; standardmäßig 5). Jede
Änderung gilt sofort und bleibt gespeichert. **Vorschaubild-Cache löschen** entfernt die auf diesem
Computer gespeicherten Vorschaubilder, um Speicherplatz freizugeben; Fotos oder etwas auf der Kamera
wird dabei nicht gelöscht.

Der Name der Kamera erscheint, wenn Sie auf den Punkt oben links zeigen.

## Beenden

Das X oben rechts beendet Futschi. Ein laufender Download wird abgebrochen, ohne eine unvollständige
Datei zu hinterlassen, und die Verbindung zur Kamera wird ordentlich getrennt.

## Unterstützte Kameras

Futschi wurde mit der **X100V** getestet. Auch diese Fujifilm-Kameras sollten funktionieren, weil
die verwendete Kamera-Bibliothek (libgphoto2) sie kennt:

| Serie | Modelle |
|---|---|
| X100 | X100F, X100V, X100VI |
| X-T | X-T1, X-T2, X-T3, X-T4, X-T5, X-T10, X-T20, X-T30 |
| X-H, X-Pro | X-H1, X-H2, X-H2S, X-Pro2, X-Pro3 |
| X-E, X-S, X-M, X-A | X-E1, X-E2, X-E3, X-E4, X-E5, X-S10, X-M1, X-M5, X-A2, X-A5 |
| GFX | GFX 50S, GFX 50R, GFX100, GFX100 II, GFX 100S |
| X kompakt | X10, X20, X30, X70, XF1, X-S1 |
| FinePix A, AV, E | A220, A330, A610, A800, A820, A920, AV-150, E900 |
| FinePix F | F20, F30, F31fd, F40fd, F50fd, F60fd, F70 EXR, F80EXR, F100fd, F200 EXR |
| FinePix S, SL, HS | S100fs, S1000fd, S1500, S1800, S2000HD, S2500HD, S2950, S2980, S4200, S4300, S4850, S5700, S5800, S6500fd, S7000, S8600, S9500, SL1000, HS30EXR |
| Weitere FinePix | H20EXR, JX370, S5 Pro, T200, Z35, Z100fd, Z700EXR |

Modelle, die nicht in der Liste stehen, funktionieren vielleicht auch. Bei manchen alten Modellen
kann das Herunterladen fehlschlagen.

## Wenn etwas nicht funktioniert

**Futschi meldet, dass libgphoto2 fehlt.** Unter Linux braucht es diese Kamera-Bibliothek. Installieren
Sie sie mit 
- `sudo pacman -S libgphoto2` unter Arch, 
- `sudo dnf install libgphoto2` unter Fedora
- `sudo apt install libgphoto2-6t64` unter Ubuntu 24.04

Auf dem Mac laden Sie Futschi.app noch einmal herunter. Haben Sie Futschi mit `cargo install`
installiert, geben Sie im Terminal `brew install libgphoto2` ein.

Unter Windows entpacken Sie die ganze Zip-Datei und starten Sie futschi.exe von dort: Es braucht die
anderen Dateien daneben.

**Futschi startet auf dem Mac nicht.** Der Mac lehnt es zuerst ab, weil es nicht bei Apple
registriert ist.

- Versuchen Sie, es zu öffnen, und wählen Sie dann in Systemeinstellungen › Datenschutz &
  Sicherheit **Dennoch öffnen**.
- Meldet der Mac, dass Futschi beschädigt ist, laden Sie es noch einmal herunter. Bleibt die Meldung,
  geben Sie im Terminal `xattr -dr com.apple.quarantine /Applications/Futschi.app` ein. Das schaltet
  Apples Prüfung für Futschi ab; tun Sie es nur mit einer Datei von der Release-Seite.
- Meldet der Mac, dass Futschi nicht unterstützt wird, läuft es auf ihm nicht: Es braucht einen
  Apple-Prozessor, M1 oder neuer, und macOS 14 oder neuer. Für Intel-Macs gibt es keine Version.
- Passiert gar nichts, geben Sie im Terminal `/Applications/Futschi.app/Contents/MacOS/futschi` ein.
  Dort steht dann, was schiefgegangen ist.

**Futschi startet unter Windows nicht.** Windows warnt zuerst davor, weil es nicht signiert ist.
Futschi braucht ein 64-Bit-Windows ab Version 10.

- Meldet ein blaues Fenster „Der Computer wurde durch Windows geschützt“, wählen Sie **Weitere
  Informationen** und dann **Trotzdem ausführen**. Tun Sie es nur mit einer Datei von der
  Release-Seite.
- Blockiert Smart App Control Futschi, lässt Windows für eine einzelne App keine Ausnahme zu. Sie
  können Smart App Control nur ganz ausschalten, in Windows-Sicherheit › App- und Browsersteuerung.
  Das gilt dann für alle Apps, und manche Windows-Versionen schalten es erst nach einem Zurücksetzen
  wieder ein.
- Meldet Windows, dass eine `.dll`-Datei fehlt, entpacken Sie die ganze Zip-Datei noch einmal und
  starten Sie futschi.exe aus dem neuen Ordner. Für den Desktop legen Sie eine Verknüpfung an;
  verschieben Sie futschi.exe selbst nicht.
- Ist futschi.exe nach dem Entpacken weg, hat sie vielleicht der Virenscanner entfernt. Sehen Sie in
  Windows-Sicherheit › Viren- & Bedrohungsschutz › Schutzverlauf nach.

**Die Kamera wird nicht gefunden.** Prüfen Sie den Verbindungsmodus (siehe oben). Die Kamera
übernimmt einen neuen Modus erst, wenn Sie sie abziehen und wieder anschließen. Versuchen Sie ein
anderes Kabel oder einen USB-Anschluss direkt am Computer.

**Die Kamera kann nicht geöffnet werden.** Vielleicht verwendet sie gerade ein anderes Programm.
Schließen Sie andere Fotoprogramme und schließen Sie die Kamera dann neu an. Auf dem Mac sind das oft
Fotos oder Digitale Bilder. Hilft das Schließen nicht, geben Sie im Terminal `killall ptpcamerad` ein
und versuchen Sie es noch einmal.

**Windows lässt Futschi nicht an die Kamera.** Der Kameratreiber von Windows sperrt andere Programme
aus. Ersetzen Sie ihn durch den Treiber WinUSB. Das ist nur einmal nötig und braucht
Administratorrechte. Danach sehen der Explorer und andere Fotoprogramme die Kamera über USB nicht
mehr, bis Sie es rückgängig machen.

1. Schließen Sie die Kamera im oben genannten Verbindungsmodus an und schalten Sie sie ein.
2. Laden Sie [Zadig](https://zadig.akeo.ie) herunter und starten Sie es. Es muss nicht installiert
   werden.
3. Schalten Sie **Options › List All Devices** ein; sonst bleibt die Liste leer.
4. Wählen Sie die Kamera aus der Liste. Die X100V heißt dort **USB PTP Camera**.
5. Prüfen Sie die **USB ID**: Sie muss mit `04CB` beginnen, das steht für Fujifilm. Bei jedem anderen
   Gerät, etwa der Maus oder der Webcam, würde dieses danach nicht mehr funktionieren.
6. Lassen Sie rechts vom Pfeil **WinUSB** stehen und klicken Sie auf **Replace Driver**. Warten Sie,
   bis Zadig den Erfolg meldet; das kann ein paar Minuten dauern.
7. Ziehen Sie die Kamera ab, schließen Sie sie wieder an und starten Sie Futschi neu.

Hat es geklappt, steht die Kamera im Geräte-Manager unter **USB-Geräte** statt unter **Tragbare
Geräte**. Um es rückgängig zu machen, klicken Sie sie dort mit der rechten Maustaste an, wählen Sie
**Gerät deinstallieren**, setzen Sie das Häkchen, das auch den Treiber entfernt, und schließen Sie die
Kamera neu an.

**Die Kamera gibt keine Fotos heraus.** Schalten Sie sie aus und wieder ein.

**Es fehlen Fotos.** HEIF-Fotos (`.HIF`), die neuere Kameras aufnehmen können, werden noch nicht
angezeigt.
