# Guía para colaboradores con el ejecutable existente

Esta guía explica cómo preparar una copia de desarrollo cuando el colaborador ya posee:

1. Un fork o clon de este repositorio.
2. El archivo autocontenido `CTR.exe` generado por el proyecto.

> [!IMPORTANT]
> **El repositorio por sí solo no permite producir una versión jugable**, porque Git no contiene el juego, la BIOS, la configuración ni los binarios finales. Si el colaborador ya tiene el `CTR.exe` autocontenido, esos componentes están dentro del ejecutable y puede importarlos localmente con el script incluido.

Los archivos importados permanecen ignorados por Git. No deben incluirse en commits, forks, pull requests o releases públicos.

## 1. Clonar el fork

```powershell
git clone https://github.com/USUARIO/ctr-cloudflare.git
cd ctr-cloudflare
```

## 2. Importar el runtime desde CTR.exe

Ejecuta PowerShell desde la raíz del repositorio:

```powershell
.\tools\setup-from-exe.ps1 -ExePath "C:\ruta\a\CTR.exe"
```

El script valida el footer `CTRPKG01`, extrae el ZIP interno y prepara automáticamente:

```text
assets/ctr-60fps/ctr-60fps.bin
assets/ctr-60fps/ctr-60fps.cue
vendor/duckstation-netplay/bin/x64/bios/scph5501.bin
vendor/duckstation-netplay/bin/x64/settings.ini
vendor/duckstation-netplay/bin/x64/ctr-host.exe
vendor/duckstation-netplay/bin/x64/ctr-guest.exe
vendor/duckstation-netplay/bin/x64/...runtime de Qt y DuckStation
```

Si esas carpetas ya contienen archivos, el script se detiene para no sobrescribir trabajo local. Para actualizarlas intencionalmente desde otro ejecutable:

```powershell
.\tools\setup-from-exe.ps1 -ExePath "C:\ruta\a\CTR.exe" -Force
```

Al finalizar muestra los hashes SHA-256 del juego y la BIOS. Dos jugadores deben utilizar el mismo build del juego y del emulador para reducir el riesgo de desincronización.

## 3. Instalar herramientas según lo que modificará

| Área | Herramientas necesarias |
| --- | --- |
| Launcher | Rust estable y Cargo |
| Worker/Durable Object | Node.js, pnpm y Wrangler |
| DuckStation/GGPO en Windows | Visual Studio C++, Qt y dependencias nativas de DuckStation |
| AppImage de Linux | Docker con Buildx |
| Lógica del juego/60 FPS | CTR-ModSDK, toolchain MIPS/PSX y una copia propia del juego |

No necesita una cuenta Cloudflare para modificar el launcher o seguir usando el Worker público configurado actualmente. Necesita su propia cuenta solamente si cambia el protocolo/servidor o quiere desplegar una instancia independiente.

## 4. Verificar el proyecto

Launcher:

```powershell
cd client
cargo test
cargo build --release
cd ..
```

Worker:

```powershell
pnpm install
pnpm cf-types
pnpm check
pnpm test
```

Si pnpm bloquea el script de `workerd`, ejecuta `pnpm approve-builds`, aprueba solamente `workerd` y repite la instalación.

## 5. Elegir qué componente modificar

### Launcher, salas o proxy

Modifica `client/src`. Para volver a producir el ejecutable autocontenido:

```powershell
.\client\package.ps1
```

Resultado:

```text
client/dist/CTR-Online.exe
```

### Worker o Durable Object

Modifica `src` y `test`. Para ejecutar localmente:

```powershell
pnpm dev
```

Si cambia el protocolo, debe recompilar el launcher con la URL del nuevo Worker y actualizar simultáneamente a todos los jugadores.

### DuckStation o GGPO

Modifica `vendor/duckstation-netplay`. El ejecutable importado permite probar el proyecto tal como estaba, pero los cambios en C++ no aparecen hasta recompilar `duckstation.sln` y reemplazar `ctr-host.exe` y `ctr-guest.exe` dentro de `vendor/duckstation-netplay/bin/x64`.

### CTR y el parche de 60 FPS

Modifica `vendor/ctr-modsdk`. El BIN importado ya contiene la versión actual del parche, pero cualquier cambio nuevo requiere recompilar la modificación con el toolchain MIPS/PSX y aplicarla sobre una copia propia del juego. Después debes reemplazar `assets/ctr-60fps/ctr-60fps.bin`.

## 6. Crear un pull request

Antes de confirmar cambios:

```powershell
git status
```

El juego, BIOS, ejecutables y dependencias locales no deben aparecer porque están cubiertos por `.gitignore`. El pull request debe contener solamente código fuente, scripts, pruebas o documentación.

## Compatibilidad entre jugadores

Todos deben ejecutar versiones compatibles de:

- `ctr-60fps.bin`.
- `ctr-host.exe` / `ctr-guest.exe`.
- Protocolo del launcher.
- Worker y Durable Object.

Una diferencia en cualquiera de estas piezas puede manifestarse como desincronización, bloqueo, pantalla roja o partida detenida en `0 FPS`. Hasta que exista una negociación automática de versión, comparte siempre el mismo ejecutable generado con todos los participantes.
