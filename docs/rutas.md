# Recorridos terrestres de AidFlow

El simulador incluye carreteras de [© OpenStreetMap contributors](https://www.openstreetmap.org/copyright). Las posiciones de vehículos se calculan dentro del ejercicio. El ejercicio admite [señales externas](../feeds/README.md). Las [posiciones GPS](gps.md) se gestionan exclusivamente en operaciones de campo privadas. Una vía dibujada puede estar cerrada, restringida, afectada por una emergencia o resultar inadecuada para el vehículo elegido. Usa la aplicación exclusivamente para simular decisiones.

## Cobertura incluida

La base contiene **506 recorridos con sentido de marcha** entre 23 localidades. Los dos sentidos se calcularon por separado sobre una red vial. De los recorridos, 90 corresponden a Panamá, 156 a Costa Rica y 260 cruzan entre ambos países.

| País | Localidades conectadas |
| --- | --- |
| Panamá | Ciudad de Panamá, Colón, Balboa, Penonomé, Chitré, Las Tablas, Santiago, David, Puerto Armuelles y Almirante |
| Costa Rica | San José, Alajuela, Cartago, Limón, Puntarenas, Liberia, Quesada, Heredia, Cañas, Golfito, La Cruz, Ciudad Cortés y Sixaola |

Por ejemplo, las rutas calculadas desde Ciudad de Panamá hasta David y Santiago miden 439 km y 250 km. Los trayectos de vuelta miden 440 km y 249 km. Las distancias corresponden a puntos de referencia de cada población. El ejercicio no incluye los trámites ni las condiciones de cruce de frontera.

Para La Palma, Jaqué, Bocas del Toro y El Porvenir faltan conexiones viales con el resto de la red en este cálculo. El buscador de carreteras también devuelve un resultado vacío para cualquier par fuera de cobertura. Las conexiones esquemáticas, incluidas las marítimas y aéreas, sirven para visualizar supuestos del ejercicio.

## Desvíos durante la simulación

Para **479 de los 506 sentidos** se encontró una alternativa local de entre 1 y 75 km adicionales. Se prueban varios puntos de corte en el trazado, se excluyen aristas que pasan por la zona del incidente y se busca una reconexión en la red dirigida. Se conserva una geometría alternativa por sentido. Los campos `fork`, `cut` y `join` indican el inicio del ramal, el cierre simulado y la reincorporación en diezmilésimas del recorrido. El kilometraje se calcula antes de simplificar la línea.

El modelo usa un corte hipotético por sentido de marcha. El marcador es ilustrativo y no identifica un puente real. Los trayectos de regreso se vuelven a evaluar en su propia red. Un recorrido sin ramal disponible puede requerir espera. La posición del vehículo y el tiempo de recorrido son simulados. El cálculo no prueba la transitabilidad física ni las condiciones de tráfico.

## Método y precisión

1. El generador conecta las referencias de localidades de `api/src/places.json` al nodo de vía para automóviles más cercano dentro de su entorno, hasta 3 km. Para las 23 localidades conectadas el mayor ajuste fue de 803 metros, redondeando hacia arriba.
2. Construye un grafo dirigido. Toma en cuenta sentidos únicos, rotondas, restricciones básicas de acceso, barreras y giros simples con un nodo intermedio. Las calles residenciales y de convivencia se incluyen alrededor de las localidades. Se excluyen caminos rurales de tipo `track`, recorridos peatonales y ferris.
3. Busca la ruta de menor tiempo teórico por clase de vía mediante Dijkstra. Las ponderaciones de selección son convenciones del modelo. El tiempo de un viaje simulado depende además de la configuración del vehículo y las demoras. El cálculo omite límites específicos de altura o carga, restricciones por hora, giros complejos y muchos factores del estado de las carreteras.
4. Mide el recorrido sobre los vértices originales mediante distancias de círculo máximo antes de redondear a kilómetros enteros. Para dibujar, simplifica la geometría y comparte segmentos entre rutas. La longitud aparente de la línea puede diferir de la distancia presupuestada.
5. El generador comprueba la continuidad de todos los segmentos, su proximidad a las localidades y la correspondencia con los kilómetros de la API. El navegador reconstruye la línea localmente sin enviar ubicaciones a un servicio de mapas.

## Fuentes y licencia

Los datos de carretera de `web/src/roads.json`, `api/src/distances.json` y `api/src/detours.json` se publican bajo la [Open Database License 1.0](https://opendatacommons.org/licenses/odbl/1-0/) con atribución a [© OpenStreetMap contributors](https://www.openstreetmap.org/copyright). Pueden descargarse desde el repositorio junto con el código del generador. La licencia MIT del código se aplica por separado. El fondo cartográfico y el catálogo de localidades usan [Natural Earth](https://www.naturalearthdata.com/about/terms-of-use/).

Los extractos de [Panamá](https://download.geofabrik.de/central-america/panama.html) y [Costa Rica](https://download.geofabrik.de/central-america/costa-rica.html) proceden de Geofabrik. Esta versión usa los archivos del 13 de diciembre de 2026.

| Archivo original | SHA-256 |
| --- | --- |
| `panama-261213.osm.pbf` | `24dab4d00a0fa5917d46f735b52ce8fca9e6b713a31cc51ce6e7b6a76827e25d` |
| `costa-rica-261213.osm.pbf` | `ce3e9ba8dd553df1c2af87305c8fd866f18294d8251a2cc0f50f82f7a2dbdf10` |

## Regeneración opcional

Los archivos de la demo ya están calculados. Para actualizarlos, descarga los dos extractos de la misma fecha a una carpeta de datos. Si solo están disponibles fechas posteriores, ajusta `DATE` en el generador y conserva los nombres fechados. Para ampliar la región, añade el código del país y el nombre base del extracto a `SOURCES` y comprueba sus fronteras y las condiciones del proveedor. La constante que construye los enlaces de origen presupone extractos de Centroamérica.

Ejecuta desde el proyecto con Python 3.12 y un entorno virtual independiente.

```sh
python3.12 -m venv /ruta/al/entorno
/ruta/al/entorno/bin/python -m pip install osmium==4.4.0
/ruta/al/entorno/bin/python tools/build_roads.py /ruta/a/los/extractos
/ruta/al/entorno/bin/python tools/build_detours.py /ruta/a/los/extractos
```

Revisa los cambios de cobertura y los ejemplos antes de volver a compilar la API y la interfaz. Ambos componentes deben compartir la misma versión de la base vial.
