# M2EXTERNAL y cliente de Everfall · 19/12/2026

## ¿Dónde están los archivos?

### Takeaway
El proyecto activo está en F:, el original verificado en D: y el enlace de recursos de F: apunta a una carpeta ausente de C:. [Proyecto](file:///F:/Azoth/) · [Fuente](file:///D:/Games/New%20World/) · [Estado F:](file:///F:/Azoth/private-client/state/client-source.json)

### Cited Findings
- `Get-Disk`, `Get-Partition`, `Get-Volume` (GiB libres/total): [D: M2EXTERNAL](file:///D:/) Verbatim USB NTFS 628,3/931,5; [F: Dev](file:///F:/) WD NVMe ReFS 389,2/465,8; [C:](file:///C:/) Samsung NVMe NTFS 636,3/1861,9. Los tres figuraban Healthy.
- Steam solo enumeraba C:; allí faltaban `appmanifest_1063730.acf` y `common\New World`. En D: 79 `.pak` de primer nivel, 73.657.627.292 bytes. [Bibliotecas:5](file:///C:/Program%20Files%20%28x86%29/Steam/steamapps/libraryfolders.vdf) · [Assets](file:///D:/Games/New%20World/assets/)
- `Get-FileHash`, `VersionInfo`, `fsutil hardlink list`: tres EXE `1.460.6033.6024067`, 179.214.008 bytes, una ruta por archivo. SHA-256 [original D:](file:///D:/Games/New%20World/Bin64/NewWorld.exe) `30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`; privados [F:](file:///F:/Azoth/private-client/runtime/Bin64/NewWorld.exe) y [D:](file:///D:/Dev/Azoth/private-client/runtime/Bin64/NewWorld.exe) `97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c`. Coinciden con sus entradas del [atlas:4–10,28–34](../../../research/atlas/builds.json). La igualdad de [STATUS:14](../../../docs/archive/logs/status.md) vale para la versión; los bytes difieren.
- `Get-Item` y `Test-Path` sobre el destino de cada junction `private-client\runtime\assets`: [F:\Azoth](file:///F:/Azoth/private-client/runtime/) → `C:\Program Files (x86)\Steam\steamapps\common\New World\assets` ausente; [D:\Dev\Azoth](file:///D:/Dev/Azoth/private-client/runtime/) → `D:\Games\New World\assets` accesible. Ambos registros guardan los hashes medidos y `preserved`, con raíces distintas: [F:](file:///F:/Azoth/private-client/state/client-source.json) · [D:](file:///D:/Dev/Azoth/private-client/state/client-source.json).

### Inferences
- Los hashes guardados en F: siguen siendo válidos aunque la ubicación esté obsoleta. [Estado F:](file:///F:/Azoth/private-client/state/client-source.json)

### Gaps
- Sin verificar integridad de paquetes ni arranque. Sin leer valores de entorno ni modificar instalaciones.

## ¿Cómo incorporar otra máquina en solo lectura?

### Takeaway
Separar diagnóstico y arranque. Mostrar fuente, copia privada del checkout activo y destino efectivo de recursos. [Rutas:7–11](../../../lab/paths.py)

### Cited Findings
- `--install` pasa a `-InstallRoot`. El lanzador admite `AZOTH_GAME_INSTALL`, busca Steam por ruta convencional, registro y VDF, y comprueba el EXE. Puede enlazar binarios auxiliares o conservar una copia privada distinta. La creación de la junction depende de `Test-Path`; no compara destinos. [CLI:88–100](../../../lab/game.py) · [Lanzador:6,92–132,160–241](../../../services/launcher/src/Start-NwPrivate.ps1)

### Inferences
1. Priorizar ruta explícita; si falla, informar. Después considerar configuración local, bibliotecas Steam y opcionalmente `Games\New World` en volúmenes montados. Usar la etiqueta como pista; evitar fijar D: o elegir entre candidatos ambiguos. [Detección actual](../../../services/launcher/src/Start-NwPrivate.ps1)
2. Excluir árboles privados como fuente. Verificar SHA-256 completo por rol, identidad física independiente del EXE, presencia de paquetes y destino real de cada junction, incluso rota. Bloquear ante discrepancias. Pasar la raíz por sí solo no garantiza corregir el enlace. [Atlas](../../../research/atlas/builds.json) · [Estado F:](file:///F:/Azoth/private-client/state/client-source.json)
3. Mostrar espacio libre y dependencia del USB. Si se desconecta, indicar «fuente ausente». Terminar sin crear enlaces, copiar, escribir configuración ni arrancar; separar cualquier reparación. [Reglas](../../../AGENTS.md)

### Gaps
- Propuesta sin implementar. No se ensayaron desconexión, cambio de letra ni reparación del enlace.
