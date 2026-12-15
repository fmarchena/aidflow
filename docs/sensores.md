# Monitoreo ambiental en AidFlow

## Ejercicio público

Abre **Estrategia → Puntos y cadena de frío** en una sesión nueva de Panamá. En Camión 01 aplica 120 minutos de autonomía y 10 de reserva. Pulsa **Preparar envío frío**, desactiva el inicio automático del reloj y pulsa **Iniciar viaje**.

1. En el mismo panel, pulsa **Cerca del límite**. La lectura simulada de 7,7 °C activa un aviso preventivo.
2. Pulsa **Humedad alta**. El supuesto del ejercicio usa 88 % de humedad relativa (HR), por encima del límite ficticio de 75 %. También puedes practicar una falla de refrigeración con **Calor** o una pérdida de comunicación con **Sin señal**.
3. Vuelve a **Estable**. Avanza hasta la llegada con **Siguiente hito**. La incidencia permanece en la guía y el ejercicio retiene las ocho raciones aunque los últimos valores sean normales.

El ejercicio genera valores sintéticos, con una pequeña variación en función del reloj. Los límites de entrenamiento de 2 a 8 °C y 30 a 75 % HR sirven para demostrar los controles. No corresponden a una recomendación de conservación. Los cambios los registra el servidor en la sesión del ejercicio. El simulador nunca escribe lecturas en Campo.

## Piloto privado

1. Configura los productos, cámaras y vehículos según [Puntos y cadena de frío](cadena-frio.md). Abre **Campo → Sensores** con una cuenta de administración o gestión.
2. Elige un vehículo, un contenedor de una guía fría reservada o en tránsito, o un punto con cámara operativa. El contenedor se identifica por la guía. Indica un alias de equipo, por ejemplo `FR-01`. Evita nombres de personas, placas, direcciones Bluetooth y otra información identificable.
3. Introduce límites del equipo basados en el producto y el protocolo vigente, intervalo máximo entre muestras en minutos y duración del vínculo en horas. Si se vigila una carga, se comprueba además el rango del producto. Una lectura que supera cualquiera de los límites aplicables requiere revisión.
4. Pulsa **Vincular y emitir clave**. Guárdala en la pasarela. Se muestra una sola vez durante un minuto, se oculta al cambiar de pestaña y solo autoriza la escritura de ese vínculo. **Cambiar clave** revoca inmediatamente la anterior. Cada asignación dura de 1 a 720 horas.
5. Comprueba que aparecen la lectura, la fecha y, si se envía, el voltaje. En **GPS** la persona que comparte ubicación debe aceptar por separado el [vínculo GPS](gps.md). Solo se muestran posiciones autorizadas recibidas desde el inicio del vínculo. Una cámara utiliza la referencia de la localidad y se distingue por el icono de almacén. El sensor no envía coordenadas.
6. Para cambiar de vehículo o punto, pulsa **Desvincular** y crea un vínculo nuevo con el mismo alias. El histórico anterior conserva su destino y la clave previa deja de funcionar. La llegada o cancelación cierra el sensor del contenedor. Los sensores de vehículo y cámara pueden continuar con otros envíos hasta el cierre o el vencimiento.

### Qué sucede ante una alerta

| Situación | Comportamiento |
|---|---|
| Lectura a 0,5 °C o menos de un límite o a tres puntos de HR | Aviso preventivo en Campo. |
| Tres temperaturas consecutivas con tendencia al mismo límite | Estimación lineal cuando se anticipa alcanzarlo dentro del intervalo o en diez minutos, lo que sea menor. Requiere al menos 20 segundos de muestras. Por sí sola no retiene mercancía. |
| Cámara vinculada con datos ausentes, atrasados o fuera de límites | Se bloquea el ingreso de stock refrigerado. Se comprueba nuevamente al recibir traslados entre centros. |
| Salida con sensor activo y sin lectura reciente válida | Se impide salir hasta corregir la condición. |
| Desviación durante el viaje, pérdida de continuidad o retirada del sensor | La recepción incorpora la incidencia, conserva extremos y recuento por sensor y requiere revisión antes de acreditar cantidad positiva. |
| Vuelta a valores normales | Las desviaciones ya recibidas durante el viaje permanecen en el resumen. La liberación se documenta en **Entregas** con referencia al dictamen técnico. |

Las alertas se muestran dentro de la aplicación abierta, que consulta cada 15 segundos en primer plano. No hay envío de mensajes externos. El panel consulta hasta las 60 últimas muestras de cada vínculo entre los 80 más recientes, dando prioridad a los activos. Al llegar se evalúa el intervalo del viaje completo en la base de datos. La limpieza periódica elimina muestras de más de 30 días salvo viajes abiertos. El resumen queda en la guía. Los controles manuales de integridad, temperatura y dictamen se mantienen.

## Pasarela de referencia para RuuviTag

El [RuuviTag](https://ruuvi.com/ruuvitag/) transmite por Bluetooth. La [especificación RAWv2 del fabricante](https://docs.ruuvi.com/communication/bluetooth-advertisements/data-format-5-rawv2) define el formato 5. El adaptador [ruuvi_bridge.py](../tools/ruuvi_bridge.py) usa [Bleak](https://bleak.readthedocs.io/en/stable/api/scanner.html) y filtra un único identificador local. La pasarela necesita energía, Bluetooth y conexión HTTPS a la API. Un teléfono que comparte GPS no ejecuta este programa por sí solo.

En un equipo de prueba con Python 3.12, desde la raíz del repositorio, sustituye la URL y el identificador de ejemplo. La clave se solicita de forma oculta.

```sh
python3.12 -m venv .venv
.venv/bin/python -m pip install bleak
.venv/bin/python tools/ruuvi_bridge.py \
  --api https://example.org/api/aidflow \
  --tag AA:BB:CC:DD:EE:FF --serial FR-01 --seconds 15
```

El adaptador solo procesa el formato 5 del ID de fabricante 0x0499. Selecciona el último anuncio nuevo del intervalo y descarta sentinelas inválidos. La aplicación no conserva el identificador Bluetooth. La pasarela de ejemplo no tiene cola local ni recupera mediciones perdidas. La proximidad Bluetooth y el identificador de un anuncio no autentican físicamente la carga. En una validación de terreno comprueba la identidad, calibración, autonomía, alcance dentro de la caja, lectura de referencia, pérdida de señal y cambio de vehículo. Para bienes regulados exige el registrador y el procedimiento de calidad aprobados por tu organización.

## API para otras pasarelas

Utiliza `POST /api/aidflow/sensors/reading` por HTTPS, con `Content-Type: application/json` y `Authorization: Bearer <clave del vínculo>`. Este ejemplo de estructura muestra el tiempo Unix en segundos. Sustitúyelo por la hora real de captura. No envíes la clave en la URL.

```json
{"serial":"FR-01","at":1797344100,"celsius":4.625,"humidity":63.4,"mv":2977}
```

La respuesta de éxito es `true`. El identificador debe coincidir exactamente. El voltaje en milivoltios es opcional. Se rechazan muestras de más de dos minutos, futuras, anteriores a la emisión, duplicadas, separadas por menos de diez segundos o con propiedades no permitidas. La API almacena milésimas de grado y de punto porcentual. Un 401 exige revisar la credencial y el vínculo. Un 409 indica conflicto de tiempo o repetición y un 422 indica datos inválidos.

## Pruebas reproducibles

Ejecuta `python3 -B -m unittest discover -s tools` para probar el vector oficial sin radio ni red. La referencia decodifica 24,3 °C, 53,49 % HR y 2977 mV. La suite de Campo utiliza PostgreSQL desechable para validar permisos, rotación, sustitución, bloqueo, conservación de incidencias y cierre. La verificación de formato y API es independiente de la validación con un dispositivo físico.
