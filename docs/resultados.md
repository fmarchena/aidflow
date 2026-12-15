# Comparar el resultado de tres simulacros

En **Estrategia → Resultados** elige un recurso y compara cuánto recibió cada comunidad en las primeras 24 horas con la cobertura acumulada de todo el ejercicio. Las cantidades y los tiempos son simulados.

## Un ensayo con avisos de 0, 24 y 72 horas

1. Inicia **Red de Panamá** con el reloj en pausa. En **Emergencias → Tormenta en cadena** elige el área de impacto y el aviso **Ahora**. Pulsa **Simular**.
2. Decide cómo distribuir un recurso. Registra las llegadas, demoras y acuses. Usa los saltos del reloj para llegar a 24 horas desde el impacto. Si transcurrió tiempo durante la distribución, descuéntalo antes de saltar.
3. Pausa y deja que el tablero se sincronice. Abre **Resultados**, selecciona el recurso y pulsa **Guardar medición**. Expande la medición para revisar demanda, entregas, kilómetros y horas-persona.
4. Repite en dos sesiones nuevas con la misma plantilla, área, flota y cantidades. Elige avisos de **24 h** y **72 h**. Aprovecha el aviso para adelantar traslados entre centros y compara de nuevo al cumplirse 24 horas desde el impacto. Si programas la tormenta al inicio, el corte del tercer ensayo ocurre 96 horas después del inicio.
5. Compara el mínimo por comunidad junto a la cobertura de toda la red. Una media regional alta puede coexistir con una comunidad que todavía espera ayuda.

## Qué mide cada cifra

- **Ventana de 24 horas.** Cuenta entregas netas en comunidades desde el primer impacto hasta 24 horas después, incluidos ambos extremos. La primera emergencia programada determina la hora de referencia. Antes del impacto se muestra un guion. Si no hay eventos se usa el inicio de la simulación a las 08:00 del primer día.
- **Acumulado.** Incluye entregas anteriores y posteriores a la ventana. Las pérdidas se descuentan al llegar. Los traslados entre centros quedan fuera de la cobertura comunitaria.
- **Demanda.** Ambas coberturas usan la demanda vigente al consultar o guardar el resultado. La API conserva la cantidad solicitada actual, sin una serie histórica de cada cambio. Si la necesidad aumenta después de las primeras 24 horas, la cobertura de esa ventana puede bajar aunque las entregas permanezcan iguales. Guardar al llegar al corte conserva el denominador de ese momento.
- **Mínimo.** Es el porcentaje de la comunidad menos cubierta entre las que solicitaron el recurso. La cifra regional divide las unidades totales recibidas entre las solicitadas. Ambas se redondean hacia abajo. Las comunidades sin demanda aparecen con un guion.
- **Costo por unidad.** Suma el transporte cobrado por cada recurso, incluidos traslados entre centros, viajes en curso y regreso. Divide por las unidades netas recibidas en comunidades hasta el momento. Si aún no se ha entregado ninguna unidad se muestra un guion. Los viajes sin carga, mantenimiento, compras de combustible y generadores quedan fuera de esta razón.
- **Distancia y personal.** Las distancias corresponden a la parte recorrida, separada en ida y retorno, en todas las misiones. El tablero cuenta personas asignadas en cada estado y suma sus horas-persona desde el inicio. El tiempo en movimiento se obtiene de los segmentos simulados. El servicio se estima en destino con los tiempos del simulador, 10 minutos o 30 cuando viaja un socorrista. La espera reúne preparación, pausas y demoras. Las horas-persona incluyen al relevo que viaja a bordo.
- **Acuses.** Se cuentan viajes con carga que ya llegaron, incluidos los que registran recepción de cero unidades. Las entregas comunitarias y los traslados se muestran por separado. Un traslado con diferencia sigue contando como acusado. La cantidad bajo revisión permanece en el almacén hasta su resolución.

## Ejemplo de lectura

Dos comunidades piden 100 y 50 litros. En las primeras 24 horas reciben 50 y 10 litros. La red alcanza el 40 % y el mínimo es el 20 %. Si además habían llegado 30 litros antes del impacto y llegan otros 10 después del corte, el acumulado alcanza 100 de 150 litros, mostrado como 66 %. Con USD 60 en transporte para ese recurso, el costo acumulado es de USD 0,60 por litro.

## Guardado local

Cada medición conserva las cifras agregadas del recurso seleccionado y de la operación completa. El navegador admite hasta 12 mediciones por origen. Los recursos predefinidos se distinguen por categoría. Los demás aparecen como **Personalizado**, por lo que conviene comparar siempre el mismo artículo y la misma unidad. El aviso se obtiene del historial de alertas. Si ya se descartaron alertas antiguas y falta el aviso, el tablero lo marca como desconocido.

Las mediciones solo contienen valores numéricos. Se excluyen nombres, ubicaciones, personal, identificadores y claves de sesión. Permanecen disponibles en ese perfil del navegador hasta que se eliminen o se borren los datos del sitio. Usa **Eliminar medición** dentro de cada registro para quitarlo. Si el navegador bloquea el almacenamiento local, la vista en vivo sigue disponible.
