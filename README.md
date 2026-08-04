# CTR Online

CTR Online es un prototipo para jugar **Crash Team Racing de PlayStation a 60 FPS por Internet** con la menor configuración posible para los jugadores.

El proyecto combina un launcher nativo, una versión modificada de DuckStation con rollback GGPO y un relay basado en Cloudflare Workers + Durable Objects. Las distribuciones finales de Windows y Linux pueden empaquetar el emulador, la configuración y los archivos que aporte localmente quien realice la compilación.

> [!WARNING]
> El netplay sigue en fase experimental. Actualmente funciona con dos jugadores, pero se han observado desincronizaciones y una pantalla roja en determinadas partidas o mapas. Consulta [Problemas conocidos](#problemas-conocidos) antes de distribuirlo como una versión estable.

## Estado actual

- Launcher nativo para crear una sala o entrar mediante un código de ocho caracteres.
- Ejecutable autocontenido para Windows.
- AppImage autocontenido para Linux x86-64.
- Juego modificado para funcionar a 60 FPS.
- Netcode GGPO con rollback para dos jugadores.
- Relay de paquetes ENet/UDP mediante WebSocket seguro.
- Salas persistentes coordinadas por un Durable Object.
- Detección de hashes diferentes para identificar desincronizaciones.
- Teclado preconfigurado; los amigos no necesitan instalar DuckStation por separado.

No está implementado todavía:

- Inicio desde el launcher para un solo jugador.
- Partidas de tres o cuatro jugadores con Multitap.
- Espectadores, reconexión completa o migración del anfitrión.
- Actualización automática de los ejecutables.

## Colaborar usando un CTR.exe existente

> [!IMPORTANT]
> **Un fork del repositorio no es jugable por sí solo.** El repositorio no contiene juego, BIOS ni runtime compilado. Sin embargo, un colaborador que ya posea el `CTR.exe` autocontenido tiene esos componentes dentro del archivo y puede preparar su entorno local sin conseguirlos otra vez.

Desde la raíz del repositorio:

```powershell
.\tools\setup-from-exe.ps1 -ExePath "C:\ruta\a\CTR.exe"
```

El script importa localmente juego, BIOS, configuración, DuckStation y dependencias hacia las rutas que utilizan los builds. Todo queda excluido mediante `.gitignore` y no debe subirse a GitHub.

Consulta la [guía completa para colaboradores](docs/COLLABORATOR_SETUP.md) para instalar las herramientas, modificar cada componente y volver a generar el ejecutable.

## Uso para jugadores

Todos los participantes deben utilizar una compilación compatible del proyecto. No se debe mezclar una versión antigua con una nueva.

1. Abre `CTR-Online.exe` en Windows o el AppImage en Linux.
2. Escribe un nickname de 2 a 16 caracteres.
3. Un jugador selecciona **Crear partida**.
4. Comparte el código de la sala con el segundo jugador.
5. El segundo jugador escribe el código y selecciona **Unirse**.
6. CTR se inicia automáticamente cuando ambos están conectados.

En Linux puede ser necesario conceder permiso de ejecución una vez:

```bash
chmod +x CTR-Online-Linux-x86_64.AppImage
./CTR-Online-Linux-x86_64.AppImage
```

Linux utiliza X11; también funciona en escritorios Wayland que proporcionen XWayland.

## Controles del teclado

| Acción | Tecla |
| --- | --- |
| Moverse | Flechas |
| Acelerar | `Espacio` |
| Saltar / derrapar | `Z` |
| Salto / derrape alternativo | `A` |
| Usar poder | `X` |
| Frenar / retroceder | `C` |
| Mirar atrás | `V` |
| Start | `Enter` |
| Select | `Backspace` |
| Pausa del emulador | `P` |

## Arquitectura

```mermaid
flowchart LR
    A["Launcher jugador 1"] -->|"REST + WSS"| DO["Cloudflare Durable Object"]
    B["Launcher jugador 2"] -->|"REST + WSS"| DO
    A <-->|"UDP local"| H["DuckStation host"]
    B <-->|"UDP local"| G["DuckStation guest"]
    DO <-->|"Relay de datagramas ENet/GGPO"| A
    DO <-->|"Relay de datagramas ENet/GGPO"| B
    H -. "rollback y estados" .-> G
```

El Worker expone la API HTTP y dirige cada código de sala hacia una instancia de `GameRoom`. El Durable Object conserva participantes, tokens, frames y checkpoints, y retransmite los datagramas binarios. El launcher convierte ese WebSocket en un proxy UDP local para que DuckStation y GGPO funcionen como si tuvieran un enlace de red normal.

El Durable Object coordina y retransmite; no emula el juego ni calcula cada frame. Cada equipo ejecuta su propia emulación determinista y GGPO corrige predicciones mediante rollback.

## Estructura del repositorio

```text
client/                         Launcher nativo escrito en Rust
src/                            Worker y Durable Object de Cloudflare
test/                           Pruebas del protocolo y las salas
linux/                          Dockerfile y scripts del AppImage
tools/                          Importación local desde el ejecutable
docs/                           Guías de desarrollo y colaboración
vendor/duckstation-netplay/     DuckStation/GGPO modificado
vendor/ctr-modsdk/              CTR-ModSDK y modificación de 60 FPS
assets/                         Archivos locales del juego; ignorados por Git
```

## Archivos que no incluye el repositorio

Este repositorio **no contiene ni distribuye**:

- La imagen BIN/CUE de Crash Team Racing.
- Una BIOS de PlayStation.
- Ejecutables finales que incorporen esos archivos.
- Toolchains, cachés o dependencias binarias descargadas.

Para compilar una distribución debes aportar legalmente tus propios archivos y colocarlos con esta estructura:

```text
assets/ctr-60fps/ctr-60fps.bin
assets/ctr-60fps/ctr-60fps.cue
vendor/duckstation-netplay/bin/x64/bios/scph5501.bin
vendor/duckstation-netplay/bin/x64/settings.ini
```

El archivo CUE debe referenciar exactamente a `ctr-60fps.bin`. El empaquetado valida además que `settings.ini` contenga la configuración obligatoria del teclado.

El código de la modificación de 60 FPS está en `vendor/ctr-modsdk`, pero el repositorio todavía no ofrece un comando único que transforme automáticamente una copia original del juego en esos dos archivos. Esa etapa debe realizarse localmente con CTR-ModSDK y el toolchain de PSX.

## Desarrollo del Worker

Requisitos:

- Node.js y pnpm.
- Una cuenta de Cloudflare para desplegar.
- Wrangler autenticado en esa cuenta.

Instala dependencias y ejecuta las comprobaciones:

```bash
pnpm install
pnpm cf-types
pnpm check
pnpm test
```

Si pnpm informa que bloqueó el script de construcción de `workerd`, ejecuta `pnpm approve-builds`, aprueba solamente `workerd` y repite la instalación.

Inicia el Worker local:

```bash
pnpm dev
```

Despliega en Cloudflare:

```bash
pnpm deploy
```

`wrangler.jsonc` contiene el nombre del Worker, el binding `GAME_ROOMS` y la migración inicial del Durable Object. Si utilizas otra cuenta, elimina o sustituye el `account_id` antes de desplegar.

El launcher recibe la URL del servidor durante la compilación mediante `CTR_SERVER_URL`. Si no se define, una compilación de desarrollo utiliza `http://127.0.0.1:8787`.

## Compilar el cliente

El launcher requiere una instalación estable de Rust.

```bash
cd client
cargo test
cargo build --release
```

La compilación simple crea solamente el launcher. Para producir el archivo autocontenido también hacen falta DuckStation, la BIOS y la imagen del juego en las rutas indicadas anteriormente.

### Windows

Requisitos adicionales:

- Windows x86-64.
- Visual Studio con el toolchain de C++.
- Dependencias de DuckStation/Qt para Windows.
- DuckStation compilado desde `vendor/duckstation-netplay/duckstation.sln`.

Cuando `vendor/duckstation-netplay/bin/x64` contenga `ctr-host.exe`, `ctr-guest.exe`, Qt, SDL, la BIOS y `settings.ini`, ejecuta:

```powershell
.\client\package.ps1 -ServerUrl "https://tu-worker.example.workers.dev"
```

Resultado:

```text
client/dist/CTR-Online.exe
```

El script compila el launcher, comprime el runtime y lo adjunta al mismo ejecutable con el footer `CTRPKG01`.

### Linux

La construcción reproducible utiliza Docker sobre Ubuntu 22.04:

```powershell
docker buildx build --progress=plain `
  -f linux\Dockerfile `
  --target artifact `
  --output type=local,dest=linux-dist `
  .
```

Resultado:

```text
linux-dist/CTR-Online-Linux-x86_64.AppImage
```

Puedes validar la estructura y realizar una prueba de humo dentro de Linux mediante:

```bash
bash linux/validate-appimage.sh linux-dist/CTR-Online-Linux-x86_64.AppImage
bash linux/smoke-appimage.sh linux-dist/CTR-Online-Linux-x86_64.AppImage
```

## Pruebas

Pruebas del Worker y protocolo:

```bash
pnpm test
```

Pruebas del launcher, proxy y paquetes relay:

```bash
cd client
cargo test
```

Las pruebas actuales cubren creación y acceso a salas, validación de paquetes, relay binario y configuración host/guest. Todavía falta una prueba automatizada completa que ejecute dos emuladores y confirme una carrera sin desincronización.

## Problemas conocidos

- El núcleo de netplay está limitado a dos jugadores aunque el servicio de salas pueda reservar más slots.
- Algunas combinaciones de mapa/sesión han terminado en una pantalla roja con el juego detenido en `0 FPS`.
- Se han detectado hashes de estado diferentes durante algunas partidas.
- El cruce Windows–Linux necesita más pruebas de determinismo y compatibilidad de estados.
- Una desconexión durante la partida puede requerir cerrar el juego y crear una sala nueva.
- Las compilaciones de diferentes commits no tienen negociación de versión del juego; todos deben usar el mismo build.

Al reportar un fallo, incluye sistemas operativos, quién era el host, mapa, momento exacto, ping aproximado y los logs de ambos jugadores.

## Plan de trabajo

1. Reproducir y corregir la pantalla roja por mapa.
2. Localizar el primer frame de desincronización Windows–Windows y Windows–Linux.
3. Añadir un modo de un jugador sin Cloudflare.
4. Sustituir el inicio automático por estados **Listo** e **Iniciar partida**.
5. Ampliar GGPO, los mandos y el proxy UDP para soportar hasta cuatro jugadores con Multitap.

## Licencias y créditos

- DuckStation y CTR-ModSDK conservan sus avisos y licencias GPL-3.0 dentro de sus respectivas carpetas.
- GGPO-X conserva su licencia MIT en `vendor/duckstation-netplay/dep/ggpo-x`.
- Crash Team Racing y sus recursos pertenecen a sus respectivos titulares. No forman parte de este repositorio.

Este proyecto no está afiliado ni respaldado por Sony, Naughty Dog, Activision o los autores originales de los componentes utilizados.
