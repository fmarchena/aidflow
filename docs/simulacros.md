# Simulacros dinámicos

Usa datos ficticios. La simulación parte de la fecha del escenario a las 08:00. Con el reloj en marcha, el servidor calcula qué ocurrió entre dos consultas y procesa los hitos en orden, incluso si cerraste la pestaña. A 1× pasa un segundo de ejercicio por segundo real. A 900× pasan 15 minutos por segundo. Al pulsar **Siguiente hito** o un avance de tiempo, el reloj se detiene tras el salto.

## Práctica guiada en Panamá

1. Abre **Estrategia** en una sesión nueva de **Red de Panamá**. Mantén la orden inicial de 50 L de agua de Ciudad de Panamá a Santiago, Camión 01 y Equipo 01. Deja el reloj en pausa.
2. Entra en **Emergencias** y pulsa **Cerrar puente en 15 min**. El atajo toma el par origen–destino que tengas en el formulario. El cierre de prueba dura ocho horas, incluidas dos de recuperación.
3. En **Asistente**, compara vehículos. Elige Camión 01 para ver el desvío terrestre. El pronóstico anticipa la incidencia programada. La cotización inicial muestra el recorrido antes de que se produzca.
4. En **Transbordo**, selecciona Chitré, Camión 02 y Equipo 08. Pulsa **Iniciar primer viaje**. La orden ya salió. Selecciona 900× y reproduce, o pulsa **Siguiente hito** para observar el incidente sin perderte la transición.
5. A las 08:15 el trayecto de ida cambia de 250 a 261 km. El camión sigue desde su posición. La alerta muestra 11 minutos adicionales redondeados hacia arriba. Selecciona **Seguir** en el mapa. La llegada prevista en Santiago pasa de las 11:55 a las 12:05.
6. Cuando el camión llega, Santiago incorpora y vuelve a despachar los mismos lotes si el segundo equipo sigue disponible. El primer vehículo regresa a su centro. Los 50 L cuentan como entrega a la comunidad solo al recibirse en Chitré. Santiago conserva sus 75 L iniciales. Prueba a desactivar el segundo conductor antes de la llegada en otro ensayo. En ese caso los 50 L quedan en Santiago y la entrega sigue pendiente.
7. Consulta **Resultados** y **Viajes → CSV**. Abre **Coordinación y entregas** para registrar un acuse. Puedes [comparar simulacros](resultados.md), [coordinar dos equipos](coordinacion.md) o [practicar una interrupción de energía](centros.md).

## Cambios durante un viaje

**Imprevistos en tiempo real** activa una serie de hasta 12 incidentes. Anota la semilla antes de empezar. El primer evento ocurre a los 15 minutos de simulación. Los demás se separan entre 40 y 150 minutos. Con viajes activos, el generador selecciona uno de sus destinos o corredores. Sin viajes, selecciona un punto de la red. Los participantes comparten la secuencia. Detenerla cancela únicamente los imprevistos futuros. El asistente desconoce el contenido de la serie. Repite las mismas decisiones, carga, semilla y tiempos simulados para reproducirla.

**Tormenta en cadena** encadena un huracán, una inundación en un centro cercano, una interrupción del puente entre ambos puntos y otra inundación en la zona inicial. Los incidentes comienzan con 0, 45, 75 y 120 minutos de separación respecto del primer impacto. Inicia el ejercicio de inmediato o con 24 o 72 horas de aviso. Usa ese margen para trasladar mercancía, comprobar capacidades y preparar el generador. En una red con un solo centro, elige una comunidad como primera zona.

**Emergencias** también permite crear manualmente inundaciones, huracanes, sismos, incendios o cierres de puente. Se admiten hasta 48 eventos por sesión. El nivel va de 1 a 3. El impacto principal ocupa tres cuartos de la duración y después comienza la recuperación. Los puntos afectados pueden necesitar más suministros, refugio o traslados en ambulancia. Un incidente regional en un centro puede cortar su energía. Una emergencia de puente solo afecta a la carretera del par seleccionado.

| Situación del vehículo | Decisión del simulador |
| --- | --- |
| Se aproxima a una interrupción | Compara el tiempo de espera con un desvío precalculado. Exige presupuesto, autonomía, margen de mantenimiento y que aún se pueda tomar el ramal. |
| Ya pasó el punto de corte | Continúa. Al entregar, vuelve a evaluar el retorno si persiste el cierre. |
| Falta una alternativa viable | El vehículo conserva la carga. Puede esperar hasta la recuperación. Un corte manual en **Puntos → Acceso** lo detiene hasta la reapertura. |
| Está en vuelo o en el agua | Las condiciones aplican según el medio. Un puente no detiene una avioneta. Los huracanes intensos pueden interrumpir el vuelo. Pista, muelle y carretera tienen disponibilidades independientes. |
| El retraso cambia de día | Se verifica la caducidad a la llegada. Un lote vencido se registra como pérdida y la demanda queda pendiente. |
| Cambian las condiciones de la conexión | El transbordo comprueba otra vez existencias, espacio, personal, accesos y costos. Si falla, se registra el motivo y el centro retiene la carga recibida. |

El mapa usa distancias por tramos. Las paradas conservan la posición alcanzada. Los lugares del cierre y los halos del incidente son referencias del ejercicio. El generador no consulta sensores ni alertas meteorológicas externas. La [cobertura vial](rutas.md) detalla qué recorridos se calcularon con cartografía y cuáles son estimaciones.

## Almacén, vehículos y personal

- **Almacén** configura de 1 a 180 minutos de carga y hasta 12 puestos por centro. Cero puestos representa capacidad simultánea ilimitada. Las reservas ya hechas mantienen su horario. Para practicar, fija un puesto de 30 minutos y despacha dos vehículos con el reloj detenido. La segunda salida debe esperar media hora antes de cargar.
- **Inspección** retiene parte de un lote por producto y caducidad. La mercancía ocupa espacio y queda fuera de lo disponible hasta que se libera. Un acuse parcial de 42 L sobre 50 L transferidos deja 8 L en revisión si aún se pueden identificar en el centro. La confirmación no genera una segunda entrada.
- **Flota y turnos** reserva combustible y kilometraje de ida y vuelta al despacho. El desvío se carga una sola vez. Repostar ocupa 15 minutos a USD 1,20 por litro. Una revisión cuesta USD 120, ocupa una hora y reinicia el kilometraje hasta la siguiente revisión. La avería de práctica inmoviliza 90 minutos.
- Se comprueban especialidad, centro, horas, disponibilidad, regreso y descanso. Un relevo compatible comparte las horas del conductor. Sin relevo hay pausas de 30 minutos por bloques de cinco horas dentro de cada tramo terrestre largo. Tras al menos cuatro horas de servicio se reservan 30 minutos de descanso y tras ocho se reservan ocho horas. Son parámetros ficticios del ejercicio.
- **Voluntariado** admite personal sin vehículo, personal con auto y personal con auto y suministros propios. El titular conserva el vínculo con su vehículo. La capacidad del centro se comprueba al registrar la aportación.
- En cada transbordo automático se enlazan dos viajes. Para cadenas más largas, organiza el siguiente traslado al recibir el lote en el centro intermedio. El segundo vehículo se verifica al planificar y al recibir, sin bloquearlo durante el primer viaje.

## Cómo recomienda el asistente

El backend Rust explora hasta 512 combinaciones con el mismo destino, producto, cantidad y requisito de socorrista. Evalúa la primera tripulación viable por vehículo y simula dos versiones de la misión en copias del tablero. La primera incorpora los eventos anunciados y la segunda suma una interrupción de una hora a medio camino. El cálculo conserva la opción original como referencia cuando es viable y muestra hasta cinco alternativas.

El criterio suma el tiempo previsto con pesos 75 % y 25 % para los dos ensayos, un segundo por dólar, una penalización de 24 horas proporcional a la carga perdida y cinco minutos por punto de riesgo. Hay un punto por demora, otro por carretera estimada y dos si hay pérdidas. Son ponderaciones para comparar ejercicios. Una opción rápida por aire puede quedar primera aunque cueste más. El asistente no realiza despachos. El operador elige y el servidor valida la orden con el estado vigente.

## Límites

Se trata de un simulador de entrenamiento. El avance por semilla es reproducible si dejas las [fuentes externas](campo.md) en Solo consulta. Vincularlas introduce variaciones según la hora y las observaciones disponibles. Los fenómenos se aplican por punto o corredor, sin modelos físicos de propagación. Las posiciones son interpoladas, las carreteras usan una base precalculada y tanto los medios aéreos como las embarcaciones siguen trayectos ilustrativos. La sesión dura 24 horas reales. La primera apertura y las previsiones requieren conexión. El modo sin conexión conserva una copia local y deja pendientes los cambios hasta verificarlos con el servidor.
