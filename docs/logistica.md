# Transporte y abastecimiento en AidFlow

Una sesión nueva abre **Red de Panamá**. Si el navegador conserva otra sesión, abre el selector de escenario y elige **Red de Panamá**. Para experimentar sin modificar una operación, abre **Catálogos** e importa [Panamá](panama.json) o [Corredor andino](andes.json). Ambas copias usan fechas fijas y datos ficticios.

## Del proveedor a la entrega

1. En **Logística**, pide 10 L al proveedor Agua del Istmo. Comprueba que el saldo disminuye en USD 4,50. El pedido ocupa espacio y queda pendiente hasta el día siguiente. Cancelarlo antes de recibirlo libera el importe y el espacio.
2. Abre **Operaciones**, selecciona **Agua potable** y pulsa **Revisar envío**. Desde Ciudad de Panamá salen 250 L a David, 10 L a Santiago y 140 L a La Palma. Dos vehículos terrestres y una lancha suman tres viajes y USD 1.134,52 de flete. **Preparar carga** descuenta el inventario y el flete. La cobertura cambia cuando se confirma la entrega.
3. En **Logística**, pulsa **Dar salida a los vehículos**. Registra 60 minutos de demora para David. Al cerrar esa entrega, indica 220 L entregados y 5 L perdidos. Los 25 L restantes regresan al inventario. Confirma completas las otras dos entregas.
4. Descarga el **Manifiesto CSV** desde el historial de envíos. Comprueba que los 400 L preparados se desglosan en 370 L entregados, 25 L devueltos y 5 L perdidos. **Actividad** ofrece el registro cronológico en otro CSV.
5. Al terminar los envíos y los turnos, avanza un día desde **Operaciones**. En **Logística**, recibe el pedido. Quedan 35 L en inventario y USD 1.860,98 disponibles del presupuesto inicial de USD 3.000.

## Diseñar una red regional

En **Catálogos → Logística**, elige **Adaptar toda la red a** para cambiar de país. También puedes elegir país y localidad para cada punto por separado. Comprueba los nombres de las comunidades, las distancias, los modos y las tarifas antes de iniciar. El cambio de país conserva las cantidades y los vehículos del borrador. Los escenarios anteriores pueden incorporar la red con **Activar logística**.

En [Corredor andino](andes.json), Bogotá abastece a Lima, Cali y Barranquilla. Elige **Alimentos** en la previsión. Las 90 cajas requieren refrigeración. Lima recibe una propuesta de 49 por avión y Barranquilla de 41 por camión. Cali queda sin asignación. Habilita la refrigeración de la camioneta y compara las tres cantidades antes de iniciar la simulación. Prueba después a reducir el presupuesto o cerrar una vía.

## Cómo se calcula el plan

- Cada escenario consolida la capacidad de sus centros en un único origen. Se admiten hasta ocho comunidades. El vehículo asignado a cada destino comparte su número de viajes entre todos sus destinos. Cada salida física mueve un producto. Los turnos de apoyo humano se pueden atender en paralelo.
- El proveedor define recurso, precio unitario en centavos de dólar, máximo por pedido y días de espera. Los pedidos y el transporte consumen el mismo presupuesto. La recepción permite indicar caducidad.
- Las restricciones incluyen acceso, peso por unidad, carga, viajes, disponibilidad, presupuesto y refrigeración. Se seleccionan primero los lotes utilizables con vencimiento más próximo. La vigencia mínima también considera la duración estimada del transporte. Si una demora hace que caduque parte de la carga, hay que contabilizar como pérdida al menos esa cantidad. Las devoluciones conservan el lote correspondiente.
- Con distancia de ida igual a cero, se calcula la distancia de círculo máximo y se multiplica por 1,30 en carretera, 1,50 en río, 1,15 en mar y 1 en avión. Se redondea hacia arriba con un mínimo de 1 km. Introduce kilómetros de ida para sustituir la estimación.
- El costo por viaje suma el cargo fijo y la tarifa por kilómetro de ida y vuelta. El tiempo previsto incluye preparación, tiempo adicional de ruta y trayecto de ida. Los viajes anteriores del mismo vehículo incluyen el regreso al origen. Los minutos son estimaciones del ejercicio. El día de la simulación avanza manualmente.

## Alcance del mapa

El mapa permite alternar entre la operación y Latinoamérica, ampliar, desplazar y consultar los destinos. El catálogo reúne 623 localidades de 24 países y territorios. La selección es parcial. Las líneas unen puntos de referencia. El ejercicio carece de navegación vial, validación de rutas transitables, GPS, tráfico en vivo, aduanas y aranceles. Usa cantidades y tarifas ficticias en USD.

La cartografía simplificada procede de [Natural Earth 5.1.2](https://github.com/nvkelso/natural-earth-vector/tree/v5.1.2/geojson), de [dominio público](https://www.naturalearthdata.com/about/terms-of-use/). Se utilizan las capas a escala 1:10 millones de países, límites administrativos de Panamá y localidades. La interfaz incluye la geometría y los nombres. El cálculo y la conservación de la sesión requieren conexión con la API.

Para regenerar el mapa, guarda en un mismo directorio los archivos `ne_10m_admin_0_countries.geojson`, `ne_10m_admin_1_states_provinces_lines.geojson` y `ne_10m_populated_places_simple.geojson` de la versión indicada. Desde la raíz del proyecto ejecuta `python3 tools/build_atlas.py DIRECTORIO`. Tanto la API como la interfaz usan los identificadores de las localidades en `api/src/places.json`.
