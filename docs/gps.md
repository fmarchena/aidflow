# Ubicación compartida en operaciones de campo

Una operación abierta permite vincular temporalmente un vehículo y una persona. **La persona asignada decide si comparte**. El mapa de campo recibe posiciones del teléfono o de una pasarela autorizada. El [simulador de estrategia](estrategia.md) usa su propio reloj y recorridos calculados, sin acceso a estas posiciones.

Consulta [Sensores ambientales](sensores.md) para combinar el mapa con lecturas de temperatura y humedad. Vincular un sensor no concede acceso al GPS.

## Qué comprar para un piloto

Para un primer recorrido, usaría un teléfono disponible y dos cuentas de prueba. Si el equipo necesita seguir transmitiendo con la pantalla apagada durante una jornada, probaría un solo FMC920 de variante latinoamericana en un vehículo de la organización. Para vehículos prestados, comprobaría la compatibilidad del puerto OBD-II antes de considerar el FMC003.

Referencias públicas consultadas el 14 de diciembre de 2026. Los precios publicados pueden cambiar. Hace falta confirmar existencias, variante, impuestos, datos móviles y condiciones de acceso a una pasarela propia. No se ha comprado ni probado un equipo físico.

| Alternativa | Precio de referencia en Panamá | Intercambio con AidFlow | Límite práctico |
|---|---|---|---|
| Teléfono ya disponible | USD 0 en equipo adicional. Hay consumo de datos y batería. | El navegador solicita permiso y envía lecturas por HTTPS. | Requiere la vista abierta en primer plano. La precisión depende del dispositivo y del entorno. |
| Teltonika FMC920, preferiblemente QKIB0 | [USD 97 más USD 15 de instalación en las oficinas del vendedor](https://www.rastreopanama.com/shop/rastreadores-vehiculares-1/fmc920-gps-compacto-teltonika-fmc920-8). Total inicial de USD 112. | [El fabricante](https://wiki.teltonika-gps.com/images/2/22/DS-FMC920.pdf#page=2) especifica LTE Cat 1, GNSS, alimentación de 10 a 30 V y batería auxiliar de 170 mAh. Requiere pasarela compatible. | Acordar montaje, configuración y alimentación con el instalador. La batería es de respaldo. |
| Teltonika FMC003, preferiblemente MCIB0 | [USD 145 en Rastreo Panamá](https://www.rastreopanama.com/shop/fmc003-gps-puerto-obdii-teltonika-fmc003-7). | [Teltonika](https://wiki.teltonika-gps.com/view/FMC003_General_description) publica las variantes de radio y explica la dependencia de marca y modelo. Conexión OBD-II y pasarela compatible. | Confirmar puerto, tensión, modelo y autorización del dueño. AidFlow recibe posiciones. El combustible y las revoluciones quedan fuera de este intercambio. |
| Alquiler de FMC920 | El [catálogo de Rastreo Panamá](https://www.rastreopanama.com/shop) anuncia un plan básico con equipo por USD 20,99, permanencia mínima de seis meses y depósito reembolsable. Seis cuotas sumarían USD 125,94 más el depósito. | Solicitar por escrito acceso al reenvío HTTPS individual antes de contratar. | La app del vendedor por sí sola no garantiza integración. Verificar periodicidad de las cuotas, SIM y términos de devolución. |

En México, [Onemap8](https://store.onemap8.com/producto/teltonika-fmc920) mostraba el FMC920 por MXN 1.260 más IVA, en preventa de siete días. En Colombia, [IP Suministros](https://tienda.ipsuministros.com/producto/pequeno-rastreador-gps-4g-lte-cat1-con-bluetooth-y-bateria-de-respaldo) indicaba COP 282.446 con IVA y cero unidades disponibles. Son referencias nacionales. Conviene solicitar precio y plazo locales en cada país.

Para cinco vehículos con FMC920 instalados, el subtotal orientativo es 5 × USD 112 = **USD 560**. El costo del primer año incluye además doce meses de conectividad por equipo, la pasarela, el soporte, los impuestos y la logística. Cotizar esos conceptos antes de escalar. Una prueba puede fallar si el equipo está bloqueado para un proveedor o si el contrato impide reenviar posiciones.

### Redes y aceptación de equipos

* En Panamá, [Tigo](https://www.tigo.com.pa/prepago) especifica LTE FDD 700 MHz, banda 28 y SIM LTE. La [ASEP](https://www.asep.gob.pa/wp-content/uploads/telecomunicaciones/imt/bandas_imt.pdf#page=9) también registra asignaciones B28 para Cable & Wireless Panamá. La asignación de espectro no garantiza servicio en una ruta determinada.
* Las variantes QKIB0 del FMC920 y MCIB0 del FMC003 incluyen B2, B4, B5, B7 y B28 según las fichas enlazadas. Pedir al proveedor la referencia exacta. Verificar bandas, APN, roaming, compatibilidad de la SIM para telemetría, cobertura y homologación con el operador en cada país.
* Acordar quién puede cambiar el destino de los mensajes, cómo se revocan permisos y qué borra cada proveedor. Verificar transporte protegido desde el dispositivo a la pasarela y HTTPS desde ella hasta AidFlow. Evaluar un enlace privado para equipos que no cifren su primer tramo.
* Pedir una prueba con dos posiciones del mismo equipo, una interrupción de cobertura y un cambio de turno. Verificar el fin del acceso anterior. Para vuelos, lancha y zonas sin red celular, comprobar disponibilidad de un enlace autorizado y compatible. El equipo vehicular LTE depende de cobertura y este mapa no cubre funciones de navegación o salvamento.

## Cómo compartir y detener

1. Coordinación añade el vehículo y la persona a la operación. En **Ubicación compartida** selecciona vehículo, responsable, fuente y duración entre 1 y 12 horas. El plazo comienza al solicitar. Solo hay una asignación por persona y una por vehículo dentro de la operación.
2. La persona asignada entra en la operación, revisa el vehículo y el plazo y acepta o cancela. Para teléfono, pulsa **Compartir ubicación** y concede el permiso del navegador. [La geolocalización del navegador](https://developer.mozilla.org/en-US/docs/Web/API/Geolocation/getCurrentPosition) requiere contexto seguro y permiso. Comprobar la política de geolocalización si se usa una vista integrada.
3. El teléfono consulta una lectura por vez y espera unos 15 segundos para la siguiente. **Detener ahora**, ocultar la página o salir de la vista cancela las siguientes consultas. Una lectura pendiente se descarta si ya no se comparte. El teléfono intenta revocar la asignación en el servidor. Si falla la red, verificar la baja al reconectar. Sin nuevas posiciones, el permiso del teléfono caduca a los tres minutos.
4. Para un equipo externo, la persona pulsa **Autorizar equipo**. Después, coordinación pulsa **Emitir clave** y configura su pasarela. La clave puede consultarse durante un máximo de 60 segundos en la vista que la emitió. **Rotar clave** sustituye la anterior y mantiene el plazo original. Una vez conectado, el equipo puede transmitir aunque el navegador esté cerrado.
5. Al finalizar, la persona o coordinación pulsa **Detener y borrar**. Esto revoca la asignación y elimina sus puntos de la base operativa mediante borrado en cascada. Para un rastreador externo, detener también el reenvío y la recogida en el equipo o servicio original. Para otra persona o vehículo se crea una nueva asignación y se obtiene un nuevo consentimiento.

La vista se actualiza aproximadamente cada 15 segundos. Una lectura de más de 60 segundos se marca sin señal reciente. El mapa muestra lecturas reales recibidas, su hora relativa y la precisión reportada cuando está disponible. Los segmentos unen muestras y se interrumpen con pausas de más de dos minutos. Las vías de referencia de [OpenStreetMap](https://www.openstreetmap.org/copyright) son parciales en Panamá y Costa Rica. El fondo local de Natural Earth evita enviar coordenadas a un servidor de mapas. La línea puede cortar curvas o coincidir con vías cerradas. La recepción del suministro se confirma en la operación, independientemente de la posición GPS.

## Acceso, retención y límites

| Cuenta o credencial | Acceso |
|---|---|
| Administración, dirección de operaciones y despacho | Con acceso a la operación abierta pueden ver las asignaciones, solicitarlas, emitir o rotar claves externas tras aceptación y cancelar. |
| Conducción, voluntariado y primera respuesta | Solo su propia asignación. Pueden aceptarla, rechazarla o finalizarla. Para transmitir desde el teléfono se necesitan sesión de usuario y permiso temporal de esa asignación. |
| Almacén, observación, auditoría, invitados del simulador | Sin acceso al seguimiento. |
| Pasarela externa | Una credencial de escritura para una asignación, formato y vigencia. No permite leer el recorrido ni gestionar cuentas. |

La API verifica identidad, operación abierta, vehículo y pertenencia del responsable. No basta con conocer el identificador del vehículo. Las credenciales de envío se almacenan como huellas SHA-256. El navegador conserva el permiso de teléfono en memoria. No almacena lecturas para enviarlas después de cerrar la vista.

Solo se consultan puntos de las últimas dos horas. Caducar, archivar la operación o perder acceso deshabilita la recepción. La limpieza física de puntos antiguos y permisos vencidos se ejecuta al asignar, en cambios de miembros o cuentas y al importar señales. Supervisar la ejecución periódica de esa importación. Si se interrumpe, los datos antiguos permanecen fuera de las lecturas, pero su limpieza física puede retrasarse. Aplicar una política de retención separada a respaldos y a cualquier pasarela ajena. Evitar registrar cuerpos, cabeceras de autorización y coordenadas en el proxy y en trazas de diagnóstico.

## Intercambio HTTPS

Las rutas reciben POST con JSON bajo `/api/aidflow/gps`. Las rutas de usuario requieren el encabezado `Authorization: Bearer <sesión>`. Los identificadores de operación, persona y vehículo son UUID. Las horas de las posiciones genéricas se expresan en milisegundos Unix UTC.

| Ruta | Datos y finalidad |
|---|---|
| `/list` | `{op}`. Devuelve hora del servidor y las asignaciones visibles, sin secretos. |
| `/assign` | `{op,vehicle,actor,source,hours,device}`. Fuente `phone`, `external` o `traccar`. Solo Traccar requiere `device`, su identificador interno positivo. |
| `/start` | `{op,id}`. Aceptación de la persona asignada. Para el teléfono devuelve un permiso temporal. |
| `/rotate` | `{op,id}`. Emite o reemplaza la clave del equipo aceptado. |
| `/stop` | `{op,id}`. Cancela y elimina el recorrido. |
| `/phone` | `{key,point}`. Exige la sesión de la persona y su permiso temporal. El punto incluye precisión. |
| `/fix` | Equipo HTTPS genérico. El encabezado usa la clave de envío de la asignación en lugar de la sesión de usuario. |
| `/traccar` | Reenvío JSON de posiciones con la clave de esa asignación y el identificador interno de Traccar. |

Ejemplo ficticio para `/fix`. Sustituir la hora por la de la lectura actual y enviar la clave de escritura exclusivamente en el encabezado `Authorization: Bearer <clave>`.

```json
{"lat":8.97,"lon":-79.53,"at":1797206400000,"accuracy":18}
```

Las coordenadas están en grados WGS84 y la precisión en metros. Se aceptan latitudes de −90 a 90, longitudes de −180 a 180 y precisión positiva de hasta 10.000 m. El equipo genérico puede omitir la precisión si la desconoce. La API rechaza muestras con más de 120 segundos de antigüedad o más de 10 segundos de adelanto. Las lecturas previas a la emisión, repetidas o separadas por menos de 10 segundos se descartan. Comprobar `stored` en la respuesta. El sistema valida la fuente y la hora, pero no puede certificar físicamente la veracidad de una coordenada.

### Traccar

[Traccar identifica ambos Teltonika](https://www.traccar.org/devices/) con el protocolo `teltonika` y el puerto de referencia 5027. Traccar decodifica los mensajes del equipo. AidFlow solo recibe el [reenvío JSON de posiciones](https://www.traccar.org/forward/).

Ejemplo mínimo de prueba para `/traccar` con el identificador numérico del dispositivo en el servidor Traccar. El identificador debe coincidir en la asignación y en ambos objetos. Usar una hora RFC 3339 actual y una posición válida.

```json
{
  "device": {"id":432},
  "position": {
    "deviceId":432, "valid":true, "fixTime":"2026-12-14T12:00:00Z",
    "latitude":8.97, "longitude":-79.53, "accuracy":18
  }
}
```

Configurar `forward.type=json` y `forward.url` con el destino HTTPS. Para una instancia aislada de un único equipo se puede definir `forward.header` con el encabezado Bearer. Según la [configuración de Traccar](https://www.traccar.org/configuration-file/) y su [implementación del reenvío JSON](https://github.com/traccar/traccar/blob/master/src/main/java/org/traccar/forward/PositionForwarderJson.java), la cabecera global depende de que coincida la URL global. Para múltiples equipos, interponer una pasarela privada que seleccione la clave vigente por equipo, descarte atributos innecesarios y no reenvíe dispositivos sin asignación. Mantener los secretos fuera de URLs, código y registros.

AidFlow compara `device.id` con `position.deviceId`, exige `valid=true`, descarta posiciones marcadas como obsoletas e interpreta precisión cero como desconocida. No guarda IMEI, direcciones, atributos adicionales ni tramas sin procesar. Confirmar el formato del reenvío en la versión instalada y probar el cierre de una asignación antes de usar una flota completa.

## Prueba reproducible

Con una base PostgreSQL local desechable ya migrada, exponer la API únicamente en localhost y definir `API` y `FIELD_TOKEN` con el administrador efímero de pruebas. Ejecutar `node tests/gps.mjs` desde `api`. El ejercicio crea cuentas temporales, usa coordenadas ficticias y comprueba acceso restringido, consentimiento, rotación, mensajes concurrentes, rechazo de datos fuera de rango, adaptación de Traccar, archivo y revocación. Descartar la base al finalizar. La prueba del adaptador usa mensajes sintéticos, sin un rastreador físico conectado.
