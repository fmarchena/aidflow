# Estrategia en tiempo real

Entra en **Estrategia**. Una sesión nueva empieza en pausa a las 08:00 del día del escenario. **Red de Panamá** presenta tres centros, tres comunidades y un presupuesto simulado de USD 25.000. **Nuevo punto** permite agregar centros o comunidades en las localidades del catálogo latinoamericano. Selecciona un punto en el mapa para consultar lotes, necesidades, capacidad y accesos.

Para probar el nuevo tablero consulta la [guía de simulacros dinámicos](simulacros.md). Incluye desvíos en marcha, imprevistos, transbordos y avisos anticipados. También puedes consultar [centros y energía](centros.md), [coordinación sin conexión](coordinacion.md) y [comparación de resultados](resultados.md).

Consulta [Puntos, despachos y cadena de frío](cadena-frio.md) para configurar la recepción y ensayar una demora antes de operar.

## Práctica de redistribución

1. Despacha 50 L de Ciudad de Panamá a Santiago. La previsión para el camión es de 250 km de ida y 249 km de regreso. Los 50 L salen del centro de origen y aparecen en camino. Santiago tiene 75 L disponibles hasta que llega el camión.
2. En **Viajes**, simula una demora de 30 minutos. Pulsa **Siguiente hito** para avanzar hasta la llegada y pausar. Santiago tiene ahora 125 L. El camión sigue asignado hasta su regreso.
3. Selecciona Santiago como origen y Chitré como destino. Envía 90 L con el segundo camión. Con **Siguiente hito** avanza hasta la entrega. Chitré aún necesita 10 L.
4. En **Voluntariado**, registra un chofer de Santiago con un alias ficticio. Activa su auto y la aportación de 10 L. El sistema registra el aporte una sola vez en Santiago y deja el auto seleccionado para el despacho. Envía esos 10 L a Chitré con el titular del vehículo. Al finalizar, Chitré ha recibido 100 L y Santiago conserva 35 L. Los primeros 50 L entre almacenes se cuentan solo como traslado.
5. Desde Ciudad de Panamá, prueba entregar cinco botiquines a La Palma. El acceso terrestre inicia cerrado. Selecciona la avioneta, un piloto y un socorrista. Observa la diferencia de costo respecto de la lancha. Si envías solo los botiquines, la solicitud de primeros auxilios sigue pendiente.
6. Despliega **Resultados** para comparar existencias, demanda, tránsito, entregas, pérdidas y tiempos. En **Viajes → CSV** descarga el detalle por lote, conductor, destino, demoras y costos.

## Reloj y recursos

- El botón de reproducción inicia el reloj. Con la casilla de reproducción automática activada, el primer despacho en pausa también lo inicia. A 1× se usa tiempo real. A 60× pasa un minuto por segundo, a 300× pasan cinco y a 900× pasan quince. Puedes preparar varios viajes con el reloj detenido.
- El servidor usa el tiempo transcurrido desde el último cambio. Si cierras el navegador, el reloj en marcha continúa. Pausa para conservar la hora. La sesión y sus dos ejercicios caducan juntos a las 24 horas reales. Sin hitos pendientes, **Día siguiente** avanza hasta las 08:00 del día siguiente.
- Un viaje lleva un producto, puede incluir un socorrista o transportar solo a ese profesional con cantidad cero. El despacho descuenta existencias y cobra ambos trayectos. La recepción es automática. El vehículo y el equipo regresan a su centro. Por defecto se reservan cinco minutos de preparación y diez en destino, o treinta si viaja un socorrista. La solicitud de asistencia se considera cubierta a su llegada. Estos tiempos son supuestos del simulador.
- Los turnos se contabilizan por día de salida. El plan debe caber en las horas disponibles y una demora posterior puede prolongarlo. Una persona con auto propio solo conduce ese auto. El ejercicio distingue chofer, piloto, capitán y socorrista. Los perfiles y la disponibilidad de pistas o muelles son ficticios. El programa carece de verificación profesional o aeronáutica.
- Se consumen primero los lotes de vencimiento más cercano que cumplan el margen a la llegada. El saldo sin fecha sale al final. Una demora puede hacer que un lote caduque en camino. El producto caducado en un centro sigue ocupando espacio. Los traslados reservan capacidad al llegar y las entregas reservan demanda desde la salida.
- **Puntos → Acceso** permite cambiar el acceso terrestre, la pista y el muelle durante una misión. Un cierre manual suspende el avance de los vehículos afectados hasta reabrir el acceso. Para ver un desvío automático en un corredor con alternativa, programa un cierre de puente desde **Emergencias**.
- **Equipo** permite incorporar más vehículos del centro y personal. La red admite 24 puntos, 48 vehículos, 80 voluntarios y 500 cambios por sesión de estrategia. Para preservar la privacidad usa únicamente datos ficticios.

## Dos ejercicios por sesión

**Estrategia** conserva su inventario, reloj y presupuesto por separado del ejercicio clásico de **Operaciones** y **Logística**. Las compras, confirmaciones manuales y saldos del ejercicio clásico permanecen en ese ejercicio. Cambia de escenario con el selector superior o retoma una sesión anterior.

La plantilla Red de Panamá y los escenarios sin red usan la geografía de demostración. Las configuraciones personalizadas con red parten del origen y los destinos configurados en Catálogos. Se toman los recursos físicos iniciales, sus lotes y la demanda restante inicial. El modo aporta su propio equipo y botiquines de práctica. Puedes abrir nuevos centros y abastecerlos con traslados y donaciones.

## Cartografía y casos

El [detalle de las rutas](rutas.md) explica la cobertura terrestre. La posición del vehículo se interpola por tramo de movimiento, respetando la preparación, las pausas, los desvíos y la descarga. Las conexiones sin trazado, marítimas y aéreas usan curvas ilustrativas. Se estima la distancia de círculo máximo multiplicada por 1,30 para carretera sin trazado, 1,15 para lancha y 1 para vuelo. La simulación carece de GPS, tráfico, navegación, tiempos de aduana, comprobaciones de calado, planes de vuelo o avisos meteorológicos en vivo.

Consulta los [diez casos documentados en Latinoamérica](aprendizajes.md) para diseñar pruebas. Son referencias para el aprendizaje. Los lugares, cantidades y resultados del ejercicio no representan una operación humanitaria real.
