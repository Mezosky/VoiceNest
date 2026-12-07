# VoiceNest

Aplicación de voz en español para una LAN de confianza. Un PC abre la sala y hasta siete más pueden entrar desde la misma red. La interfaz de escritorio en Rust presenta los canales en la barra lateral, resalta a quien habla y deja el control del micrófono junto al perfil.

## Generar el instalador en Windows

Esta entrega contiene el proyecto fuente. Para generar el ejecutable necesitas Windows 10/11 x64 con estas herramientas:

1. Visual Studio Build Tools 2022, con la carga de trabajo **Desarrollo para el escritorio con C++** y el SDK de Windows.
2. [Rust estable](https://rustup.rs/) con la cadena de herramientas `stable-x86_64-pc-windows-msvc`.
3. [Inno Setup 6](https://jrsoftware.org/isdl.php), versión 6.3 o posterior.

Descomprime el proyecto y abre PowerShell en la carpeta que contiene `Cargo.toml`. Ejecuta:

```powershell
.\build-windows.ps1
```

El script resuelve las dependencias, genera `Cargo.lock` en la primera ejecución, ejecuta las pruebas, compila en modo release y empaqueta **dist/VoiceNest-Setup-x64.exe**. Conserva el lockfile para repetir la misma resolución de dependencias. Si Inno Setup está en otra ubicación, pasa `-IsccPath 'C:\ruta\a\ISCC.exe'`.

También puedes usar el flujo **VoiceNest para Windows** desde la pestaña **Actions** en un repositorio que contenga este proyecto. Compila en Windows, instala el paquete en una carpeta temporal, compara el binario instalado con el compilado y prueba la desinstalación. El artefacto **VoiceNest-Windows-x64** contiene el instalador y el lockfile utilizado.

## Primera llamada

1. Ejecuta el instalador en ambos PCs y abre **VoiceNest** desde Inicio. El instalador usa la cuenta de Windows actual e incluye desinstalador. Los participantes solo necesitan la aplicación instalada.
2. En **Ajustes de audio**, elige tu nombre, micrófono, salida y perfil. La opción predeterminada usa los dispositivos de Windows.
3. En un PC, pulsa **Crear sala**. En el otro, abre **Salas de voz**, pulsa **Actualizar** y luego **Entrar**. También puedes pulsar una IP en la ventana del anfitrión para copiarla y usar **Unirse por IP** en el segundo PC.
4. El borde verde indica actividad de voz. **Silenciar micrófono** corta la transmisión de tus muestras de voz. **Cerrar sala** desconecta a todos. Para cambiar de dispositivo o perfil, sal y vuelve a entrar.

Si Windows pregunta por el firewall, permite VoiceNest en la red **privada**. La máquina anfitriona escucha en **UDP 51084**; los invitados usan un puerto local efímero. Si la sala no aparece, prueba la conexión por IP. Una red de invitados con aislamiento entre clientes también puede impedir la conexión directa. Si Windows bloquea el micrófono, habilita el acceso para aplicaciones de escritorio en la configuración de privacidad.

## Ruta de audio y latencia

- CPAL abre el micrófono y la salida mediante WASAPI. VoiceNest usa el formato predeterminado de cada dispositivo, mezcla los canales de entrada a mono y adapta la frecuencia de muestreo a 48 kHz. Solicita un período de 5 ms cuando el dispositivo informa un rango compatible y admite volver al búfer predeterminado.
- Cada datagrama de voz lleva 240 muestras PCM de 16 bits, un número de secuencia y la identificación del hablante. Son 5 ms de audio y aproximadamente 0,77 Mbit/s de carga PCM por flujo. El anfitrión reenvía las voces a los demás participantes.
- El receptor reordena cada flujo por separado y mezcla las voces para reproducirlas. El perfil predeterminado **Ethernet** reserva 10 ms para variaciones de llegada. **Ethernet mínimo** permite probar con una sola trama (5 ms), y **Wi-Fi** reserva 20 ms. El perfil de 5 ms tiene menos margen ante paquetes tardíos. Las colas están acotadas y el hilo de audio no espera a operaciones de red.
- **RTT** mide la ida y vuelta del cliente al anfitrión. **Bloques de audio** muestra cuántos milisegundos de muestras contenía la última entrega del micrófono y de la salida de Windows. **Tramas ausentes** cuenta los intervalos de reproducción en los que faltó la trama esperada de un hablante. **Descartes locales** cuenta la saturación de las colas de audio y las capturas que llegaron demasiado tarde al envío.

La latencia de micrófono a auriculares incluye captura, empaquetado, red, búfer y salida. Para medirla, registra en dos canales de una misma interfaz un pulso de referencia y la salida del PC receptor. Divide la diferencia en muestras por la frecuencia de la grabación. Compara al menos 30 pulsos por perfil e informa mediana y percentil 95, junto con los dispositivos utilizados. Esta entrega no incluye mediciones físicas.

## Pruebas y alcance

`cargo test` incluye validación del protocolo, mezcla con secuencias desordenadas y desbordamiento del contador, y una prueba UDP con un anfitrión y dos invitados en loopback. Comprueba reenvío, ausencia de retorno al emisor, silenciamiento, RTT, salida de un participante y cierre de la sala. El audio físico se comprueba en dos PCs con micrófono y auriculares.

VoiceNest usa un protocolo propio y todos los participantes deben usar VoiceNest. El transporte envía PCM sin cifrar y las salas son abiertas a los equipos que puedan alcanzar al anfitrión. El alcance de esta versión es una red local de confianza. Los perfiles y la selección de dispositivos duran hasta cerrar la aplicación.

La idea de conversar dentro de la misma LAN se inspira en [LanVoice de jab0c](https://github.com/jab0c/LanVoice). El código Rust, el protocolo, la interfaz y el icono de VoiceNest se crearon para este proyecto.
