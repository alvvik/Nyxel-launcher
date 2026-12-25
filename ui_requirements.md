# UI / Launcher requirements (Tauri) — notes

## Stack / goal
- **Frontend:** Tauri
- **Backend:** Rust launcher (Mojang/Minecraft JVM launcher)
- **UI style:** “Lunar client” (kroki + postęp + logi)

## UX requirements
- Pokazuj **kroki** uruchamiania (min. obecne 1/4…4/4):
  1. manifest version
  2. client.jar
  3. biblioteki + natywy
  4. start Javy
- **Progress:** chcę **rozdzielone postępy**, tzn. osobno dla faz (np. biblioteki/natywy) oraz dodatkowo sensowne liczenie per plik.
- **Logi** w UI (zamiast samych `println!`).
- **Cancel:** możliwość **przerwania** procesu (na początku priorytet: cancel podczas pobierania).

## Profile management
- Wybór profilu z UI.
- Utrzymywanie danych w existing strukturze projektu:
  - `launcher.json` (np. active_profile)
  - `profiles/<profile_id>/profile.json`
- UI powinno umożliwić ustawienie aktywnego profilu (i odczyt listy profili).

## Mod uploading
- W UI możliwość wgrywania modów.
- Docelowo proste “minecraftowe” podejście:
  - upload do `profiles/<profile_id>/game/mods/`
  - przy starcie z Fabric/Forge gra automatycznie wczyta `mods/`

## Mod loader (ważne)
- Priorytet: **Fabric**.
- Opcjonalnie: **Forge** na starszych wersjach.

## Implicacje dla implementacji backendu
Obecny launcher jest blocking i używa `println!`, więc pod Tauri potrzeba:
- wydzielić “runner”/silnik, który wysyła eventy do UI:
  - `StepChanged`, `Info/Log`, `DownloadProgress`, `Cancelled`, `Error`
- wprowadzić **cancel token** (np. `Arc<AtomicBool>`), sprawdzany podczas pobierania.
- zmienić `download_file` na wersję streamującą (chunks) i raportującą progress;
  - jeśli `content-length` jest znane → procent/bytes
  - jeśli nie → “bytes downloaded” albo indeterminate

## Co jest już gotowe po refaktorze kodu
- `main.rs` został podzielony na moduły (`launcher.rs`, `download.rs`, `config.rs`, `game_args.rs`, itd.),
  więc łatwiej dodać warstwę eventów/cancel bez przepisywania całego flow od zera.
