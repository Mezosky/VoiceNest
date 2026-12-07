# VoiceNest

Aplicación de voz en español para una LAN de confianza. Un PC abre la sala y hasta siete más pueden entrar desde la misma red. La interfaz de escritorio en Rust es deliberadamente mínima: las salas de la red y sus participantes en la barra lateral, un anillo alrededor de quien habla y dos controles, micrófono y salir.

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

1. Ejecuta el instalador en ambos PCs y abre **VoiceNest** desde Inicio. Al abrir se ve una animación breve; un clic o una tecla la saltan. El instalador usa la cuenta de Windows actual e incluye desinstalador. Los participantes solo necesitan la aplicación instalada.
2. En **Ajustes de audio** (el icono de deslizadores junto a tu nombre), elige tu nombre, micrófono, salida y perfil. La opción predeterminada usa los dispositivos de Windows.
3. En un PC, pulsa **Crear sala**. En el otro, la sala aparece en la barra lateral bajo **En tu red**: pulsa su nombre para entrar, o el icono de actualizar para buscar de nuevo. También puedes pulsar la IP que el anfitrión ve arriba a la derecha para copiarla y usar **Unirse por IP** en el segundo PC.
4. El anillo alrededor de un avatar indica actividad de voz. El botón de micrófono (o **Ctrl+M**) corta la transmisión de tus muestras de voz. El botón de salir cierra la sala para todos si eres el anfitrión. Para cambiar de dispositivo o perfil, sal y vuelve a entrar.

5. Debajo de los avatares está el chat de la sala. Escribe y pulsa **Intro**. Si llega un mensaje mientras VoiceNest no está en primer plano, su botón de la barra de tareas parpadea y el título de la ventana muestra cuántos mensajes hay sin leer.
6. Al minimizar, VoiceNest se retira a la bandeja del sistema (los iconos ocultos junto al reloj) y la llamada sigue. Un clic en el icono lo trae de vuelta; el botón derecho ofrece **Abrir VoiceNest** y **Salir**. Si llega un mensaje mientras está en la bandeja, vuelve minimizado a la barra de tareas y parpadea.

Si Windows pregunta por el firewall, permite VoiceNest en la red **privada**. La máquina anfitriona escucha en **UDP 51084**; los invitados usan un puerto local efímero. Si la sala no aparece, prueba la conexión por IP. Una red de invitados con aislamiento entre clientes también puede impedir la conexión directa. Si Windows bloquea el micrófono, habilita el acceso para aplicaciones de escritorio en la configuración de privacidad.

## Ruta de audio y latencia

- CPAL abre el micrófono y la salida mediante WASAPI. VoiceNest usa el formato predeterminado de cada dispositivo, mezcla los canales de entrada a mono y adapta la frecuencia de muestreo a 48 kHz. Solicita un período de 5 ms cuando el dispositivo informa un rango compatible y admite volver al búfer predeterminado.
- Cada datagrama de voz lleva 240 muestras PCM de 16 bits, un número de secuencia y la identificación del hablante. Son 5 ms de audio y aproximadamente 0,77 Mbit/s de carga PCM por flujo. El anfitrión reenvía las voces a los demás participantes.
- El receptor reordena cada flujo por separado y mezcla las voces para reproducirlas. El perfil predeterminado **Ethernet** reserva 10 ms para variaciones de llegada. **Ethernet mínimo** permite probar con una sola trama (5 ms), y **Wi-Fi** reserva 20 ms. El perfil de 5 ms tiene menos margen ante paquetes tardíos. Las colas están acotadas y el hilo de audio no espera a operaciones de red.
- Bajo los controles de la sala se muestran el RTT y el búfer; al pasar el cursor aparecen el resto de medidas. **RTT** mide la ida y vuelta del cliente al anfitrión. **Bloques de audio** muestra cuántos milisegundos de muestras contenía la última entrega del micrófono y de la salida de Windows. **Tramas ausentes** cuenta los intervalos de reproducción en los que faltó la trama esperada de un hablante. **Descartes locales** cuenta la saturación de las colas de audio y las capturas que llegaron demasiado tarde al envío.

La latencia de micrófono a auriculares incluye captura, empaquetado, red, búfer y salida. Para medirla, registra en dos canales de una misma interfaz un pulso de referencia y la salida del PC receptor. Divide la diferencia en muestras por la frecuencia de la grabación. Compara al menos 30 pulsos por perfil e informa mediana y percentil 95, junto con los dispositivos utilizados. Esta entrega no incluye mediciones físicas.

## Chat e historial

El chat viaja por el mismo socket UDP que la voz y no pasa por ningún servidor. El anfitrión numera los mensajes y los reenvía; cada invitado repite su mensaje con cada latido hasta verlo publicado y pide los números que le falten, así que una pérdida de paquetes retrasa un mensaje pero no lo pierde ni lo duplica. Un mensaje ocupa hasta 400 bytes.

El anfitrión conserva los últimos 200 mensajes y se los entrega a quien entra más tarde. Cada PC guarda además lo que ha visto en `%APPDATA%\VoiceNest\historial`, un archivo de texto por nombre de sala, y quien vuelve a abrir una sala con ese nombre la abre con su historial. Borra el archivo para olvidarlo.

## Pruebas y alcance

`cargo test` incluye validación del protocolo, mezcla con secuencias desordenadas y desbordamiento del contador, lectura y escritura del historial, una prueba de chat con historial para quien entra tarde, y una prueba UDP con un anfitrión y dos invitados en loopback. Comprueba reenvío, ausencia de retorno al emisor, silenciamiento, RTT, salida de un participante y cierre de la sala. El audio físico se comprueba en dos PCs con micrófono y auriculares.

VoiceNest usa un protocolo propio y todos los participantes deben usar VoiceNest. El transporte envía la voz y el chat sin cifrar y las salas son abiertas a los equipos que puedan alcanzar al anfitrión. El alcance de esta versión es una red local de confianza. Los perfiles y la selección de dispositivos duran hasta cerrar la aplicación.

La idea de conversar dentro de la misma LAN se inspira en [LanVoice de jab0c](https://github.com/jab0c/LanVoice). El código Rust, el protocolo, la interfaz y el icono de VoiceNest se crearon para este proyecto. El emblema y la animación de apertura se dibujan con vectores en `src/ui/bird.rs`; el icono de Windows es una captura de ese mismo dibujo.
