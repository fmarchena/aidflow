# Señales externas de AidFlow

`collector.py` se ejecuta una vez y termina. Usa la biblioteca estándar de Python 3.13, certificados HTTPS y el catálogo público `api/src/places.json`. Nunca recibe posiciones de vehículos, identificadores de operaciones ni datos de personas. Solo envía a los proveedores las coordenadas públicas de puntos del catálogo cuando hace falta. Para una prueba sin red y otra con red, sin publicar, desde `feeds/`:

```sh
python3 -B -m unittest -v
python3 -B collector.py --dry-run --source open_meteo --source cbp
```

`--dry-run` imprime una línea JSON por lote en la salida estándar. Omitir `--source` selecciona todas las fuentes. Las llamadas a proveedores consumen cuota también en este modo. Los datos de prueba de `test_collector.py` son ficticios y solo se usan en las pruebas.

## Ejecución

El proceso normal se inicia cada diez minutos con `python3 -B /app/collector.py`. Evita ejecuciones solapadas y reintentos en bucle. No necesita base de datos, acceso al almacenamiento de operaciones ni un volumen persistente. La caché, deduplicación y caducidad pertenecen a la API.

| Variable | Uso |
|---|---|
| `AIDFLOW_PLACES` | Ruta del archivo de localidades. En el contenedor, `/app/places.json`. |
| `AIDFLOW_COLLECTOR_TOKEN` | Secreto de al menos 32 caracteres compartido únicamente con la API. Se envía como Bearer en el POST interno. |
| `AIDFLOW_IMPORT_HOST` | Host canónico que valida la API si se contacta su servicio interno. Renderizar `INGRESS_HOST` en el manifiesto del recolector. |
| `AIDFLOW_IMPORT_URL` | Por defecto `http://api/api/aidflow/signals/import` dentro del espacio de nombres de confianza. Usa HTTPS al salir del clúster. |
| `AIDFLOW_PRIME=1` | Carga inicial **solo de clima**. Ejecución única en un trabajo separado antes del cron, con al menos 300 segundos de plazo. |
| `OPEN_METEO_API_KEY` | Opcional para el servicio contratado. Activa el dominio `customer-api.open-meteo.com`. |
| `AIDFLOW_TRAFFIC_PLACES` | Opcional. Uno a cuatro IDs públicos de `places.json` separados por comas sustituyen la rotación predeterminada. Ejemplo para Ciudad de México y Bogotá, `1159151587,1159151601`. Se consultan cada diez minutos si hay clave y cobertura. |
| `TOMTOM_API_KEY` | Opcional. Solo configurar si el contrato admite la consulta, presentación y caché temporal previstas. |

Las claves se proporcionan mediante secretos del entorno. No las pases como argumentos. La salida de diagnóstico evita URL de peticiones y cuerpos de error. Evita registrar consultas completas en proxies porque los proveedores pueden recibir sus claves en parámetros HTTPS. Se rechazan redirecciones.

Cada POST contiene `source`, `fetched` (segundos Unix UTC de la consulta), `status` y `rows`. Límite de 75 registros y 29 000 bytes por lote. El campo `at` indica la hora propia del dato salvo en TomTom, donde indica el muestreo. La API no debe renovar el dato subyacente por el mero hecho de volver a consultarlo.

- `ok` con lista vacía indica una consulta correcta sin registros que cumplan los filtros.
- `unconfigured` indica que falta una clave opcional. `error` indica que no se pudo consultar o validar la fuente.
- Los fallos de un proveedor se notifican sin detener a los demás. Un fallo de entrega a la API devuelve un código de salida distinto de cero. La carga inicial también se detiene ante un error del proveedor para no repetir peticiones con una cuota agotada.

## Cobertura y límites

**Clima.** [Open-Meteo](https://open-meteo.com/) ofrece [condiciones actuales modeladas](https://open-meteo.com/en/docs) a intervalos de quince minutos. Puede interpolar datos horarios. La coordenada representa una celda del modelo. La temperatura es a 2 m en °C, la lluvia y otras precipitaciones se acumulan en los 15 minutos anteriores en mm y el viento y las ráfagas se expresan a 10 m en km/h. Se conserva el código de tiempo WMO. No se sustituyen datos faltantes por cero.

La programación consulta Ciudad de Panamá, Santiago, David, Colón, Chitré y La Palma cada diez minutos. Las demás 617 localidades se reparten en doce grupos, uno por turno. Con el catálogo actual hay 57 o 58 puntos por consulta y 8 268 puntos al día. El arranque completo añade 623 puntos en doce grupos de hasta 55 con una pausa de 65 s al alcanzar 330. Aun contando cada punto como llamada, una carga inicial y 31 días regulares suman 256 931 puntos. Verifica antes de ampliar el catálogo los [límites por aplicación e IP](https://open-meteo.com/en/pricing) de 600 por minuto, 5 000 por hora, 10 000 por día y 300 000 por mes. El acceso gratuito está restringido al [uso no comercial](https://open-meteo.com/en/terms). Muestra atribución visible con enlace a Open-Meteo y a [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), señalando que AidFlow selecciona y normaliza los campos y calcula los efectos. Vigencia máxima de 150 minutos desde el tiempo del modelo.

**Alertas.** Se filtran las últimas 24 horas en el área de 57° S a 34° N y de 120° O a 31° O, omitiendo el cuadrante al norte de 25° N y al este de 96° O. Incluye los puntos del catálogo, las Antillas, las Guayanas y aguas vecinas. Es un filtro regional aproximado que puede incluir sucesos cercanos en países vecinos. Los eventos se consideran vigentes por un máximo de 30 minutos desde la consulta y 24 horas desde su propia fecha. Cada fuente funciona de forma independiente. Una consulta fallida no borra las últimas lecturas válidas ni extiende su vigencia.

- [GDACS, ONU y Comisión Europea](https://www.gdacs.org/feed_reference.aspx) publica RSS de dominio público. Se consulta el boletín semanal para recoger también actualizaciones de incendios e inundaciones de mayor duración. Solo se incluyen registros actuales con hora de origen reciente en sismos u hora de publicación reciente en los demás casos. Sus [estimaciones automáticas](https://www.gdacs.org/About/termofuse.aspx) pueden cambiar y no sustituyen las alertas oficiales locales.
- [USGS Earthquake Hazards Program](https://earthquake.usgs.gov/earthquakes/feed/v1.0/geojson.php) publica GeoJSON de sismos de magnitud 4,5 o mayor del último día. Un rechazo HTTP se comunica como error, sin intentar saltar restricciones.
- [EMSC-CSEM SeismicPortal](https://www.seismicportal.eu/fdsn-wsevent.html) y [GEOFON del GFZ con las redes asociadas GEVN](https://geofon.gfz.de/waveform/webservices/fdsnws.php) aportan catálogos independientes. Usamos sus servicios FDSN con una única petición regional por fuente cada diez minutos, de magnitud 4,5 en adelante y hasta 200 registros recientes por catálogo. Una respuesta HTTP 204 indica que no se encontraron eventos. Se normalizan fecha, nombre de región, coordenadas y magnitud. No se importan testimonios. Los [datos de EMSC](https://www.seismicportal.eu/terms.html) y [los de GEOFON](https://geofon.gfz.de/eqinfo/faq/) se reutilizan con atribución bajo [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
- El nivel normalizado es 0 si falta clasificación, 1 para verde, 2 para amarillo o naranja y 3 para rojo. El nivel no se deduce de la magnitud. El radio es un **supuesto del ejercicio**, no el perímetro real. En km se usan 100 para EQ y TS, 50 para FL y VO, 200 para TC, 30 para WF y 150 para DR.

**Cómo evitar impactos repetidos.** La API agrupa informes sísmicos de catálogos distintos si difieren hasta 90 segundos, 75 km y, cuando se conocen ambas, una unidad de magnitud. Usa como referencia el mayor nivel publicado y, en caso de empate, la mayor magnitud. La agrupación es aproximada. Dos réplicas muy cercanas pueden confundirse y dos estimaciones muy diferentes pueden parecer sismos distintos. Conserva los enlaces a los registros de cada catálogo. Cada grupo admite como máximo una entrada por fuente y cada candidata se compara directamente con la referencia.

En `GET /signals` las lecturas sísmicas secundarias incluyen `data.group` con la fuente y clave del informe principal. Este campo solo se calcula en la API. El tablero indica cuántos informes individuales conserva cada fuente y cuántos sucesos agrupados existen. El ejercicio vinculado recuerda el epicentro de lo ya aplicado por localidad. Una estimación sin clasificación con magnitud de 5 o más puede activar un escenario simulado de intensidad 1. Esto no altera el nivel publicado.

Para comprobar la consulta sísmica sin importar nada, ejecuta `python3 -B collector.py --dry-run --source emsc --source geofon --source gdacs`. El resultado cambia con el tiempo. Las pruebas automatizadas incluyen estimaciones compatibles, un catálogo vencido y réplicas separadas.

**Cruces.** [CBP Border Wait Times](https://bwt.cbp.gov/) publica [estimaciones](https://bwt.cbp.gov/mfaq.html) mediante [XML público](https://bwt.cbp.gov/xml/bwt.xml). El recolector asocia doce cruces con Tijuana, Mexicali, Ciudad Juárez, Nuevo Laredo, Reynosa y Matamoros. Solo recoge espera en minutos para vehículos particulares en carriles estándar abiertos, de México a EE. UU. Usa la fecha y la zona horaria publicadas para ese carril y descarta datos con más de 90 minutos. No extrapoles estos valores a tráfico urbano, carga o cruces en sentido contrario.

**Tráfico puntual opcional.** [TomTom Flow Segment Data](https://docs.tomtom.com/traffic-api/documentation/tomtom-maps/v1/traffic-flow/flow-segment-data) informa de la vía más próxima al punto consultado. Solo se retienen velocidad actual y libre en km/h, confianza de 0 a 1 y cierre, durante 20 minutos. No se guarda la geometría. La [tabla de mercados de Traffic Flow](https://docs.tomtom.com/traffic-api/documentation/tomtom-maps/v1/product-information/market-coverage) incluye Argentina, Brasil, Chile, Colombia, México, Perú y Uruguay. Panamá no figura en la tabla consultada. Por defecto se alternan dos grupos de capitales cada diez minutos, con una consulta por capital cada veinte minutos. El total previsto es de 15 624 solicitudes en 31 días. Con cuatro puntos fijos se alcanzan 17 856, por debajo de las 20 000 mensuales indicadas para este producto en [precios de TomTom](https://docs.tomtom.com/pricing). Verifica el plan, sus términos de almacenamiento y atribución y la cuota compartida antes de activarlo. Una muestra no representa toda una ciudad ni todo un recorrido.

**Reportes locales.** La API añade a la lectura los reportes viales ya aprobados por gestores, vigentes hasta una hora y sin información del autor. El origen `community` no se importa por este colector y no figura como proveedor externo. En cada localidad se publica el informe vigente de mayor impacto. El panel muestra la hora del informe y su demora. El ejercicio toma esa demora para carretera, con al menos 30 minutos de espera simulada si se informó un cierre. No modifica vuelos ni navegación. Un reporte de ciudad no implica que una ruta determinada esté cortada.

**Alternativas de tránsito evaluadas.** [Waze for Cities](https://www.waze.com/partners/wazeforcities) canaliza el acceso mediante su programa de socios. El [plan limitado de HERE](https://www.here.com/get-started/pricing/limited-plan-restrictions) excluye la gestión de activos y la optimización de rutas. Las [emergencias viales del MOP de Chile](https://rest-sit.mop.gob.cl/arcgis/rest/services/VIALIDAD/Emergencias_Vialidad/MapServer) se actualizan periódicamente y no constituyen mediciones continuas de velocidad. Estas fuentes no se consultan en el recolector. Si faltan mediciones locales válidas, el tablero conserva el estado sin muestra y no supone circulación libre.

## Qué evaluar primero para Panamá y el resto de la región

Según las páginas consultadas el 14 de diciembre de 2026, la primera opción para estimar llegadas a lo largo de un corredor es [Mapbox Directions](https://docs.mapbox.com/help/dive-deeper/directions/). La lista de lugares con tráfico para el perfil `mapbox/driving-traffic` incluye los 24 países y territorios del catálogo. Si faltan velocidades observadas recientemente, el cálculo puede usar patrones históricos. La cobertura de un país no garantiza datos actuales en una carretera concreta. La [tarifa publicada de Directions API](https://www.mapbox.com/pricing) incluye hasta 100 000 solicitudes mensuales. Los [datos de tráfico en bruto](https://www.mapbox.com/traffic-data) se ofrecen por separado mediante contrato empresarial.

Para un piloto, 16 corredores públicos dirigidos cada diez minutos consumirían 71 424 consultas en 31 días. Medir las 623 localidades con la misma frecuencia ya requeriría 2 781 072 consultas, incluso suponiendo solo una por localidad. Cada dirección de viaje cuenta por separado. Para conservar margen limitaría el presupuesto global a 80 000 consultas mensuales incluyendo pruebas, fallos y otros clientes de la cuenta. Al agotar el presupuesto, indicaría ausencia de cobertura. Antes de habilitarlo hay que verificar la cuenta y los [términos de uso](https://www.mapbox.com/legal/product-terms) para mapas, gestión de vehículos, almacenamiento y redistribución. AidFlow no realiza solicitudes a Mapbox.

Para incidentes en una zona concreta, [Waze for Cities](https://www.waze.com/wazeforcities/) permite solicitar colaboración gratuita con organismos habilitados, incluidos servicios de emergencia. La cobertura y el intercambio dependen de la aprobación y del convenio. En Panamá el piloto funciona desde ahora con los avisos locales moderados de [Campo](../docs/campo.md). Mantén las ubicaciones precisas de los voluntarios fuera de consultas a terceros.
