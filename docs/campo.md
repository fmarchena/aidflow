# Coordinar una operación de campo

**Campo** abre un espacio con sesiones privadas y datos persistentes en PostgreSQL. **Simulador** vuelve al ejercicio y cierra la sesión privada. Los cambios del ejercicio, las invitaciones, las posiciones calculadas y los incidentes ficticios quedan separados de las operaciones.

Consulta [Puntos, despachos y cadena de frío](cadena-frio.md) para configurar la recepción y ensayar una demora antes de operar.

## Flujo de un piloto

Consulta la [guía de convocatorias, donaciones y movilidad](ayudar.md) para solicitar ayuda al público. La bolsa de voluntariado y las cuentas operativas se gestionan por separado.

1. En **Usuarios**, administración crea cuentas individuales y comprueba la identidad de cada titular. Activa cada cuenta desde **Pendientes → Gestionar → Activar cuenta → Confirmar**. Para el trabajo diario conviene asignar una cuenta de dirección a quien coordine y reservar administración para altas, cambios, revocaciones y recuperación. Distribuye el acceso inicial mediante un canal privado y verifica el cambio de contraseña. Consulta los [nueve roles y el segundo factor](usuarios.md).
2. En **Campo**, administración o dirección crea una operación vacía. Usa un nombre breve y reconoce la operación seleccionada por su título y versión. Cada operación tiene sus propios equipos, inventarios y solicitudes.
3. En **Red**, registra los centros que reciben lotes y los destinos que tienen necesidades. El mapa ubica el centro aproximado de cada localidad. Confirma en terreno dónde se realizará la entrega. Usa alias y evita direcciones privadas, historias clínicas y datos de beneficiarios.
4. En **Suministros**, almacén registra los productos, sus unidades, gramos por unidad y necesidad de refrigeración. En **Red**, pulsa un destino y registra su necesidad total, incluyendo lo ya recibido y reservado. Marca las prioridades urgentes. En **Donaciones**, configura la [política de la operación](donaciones.md), registra la oferta, revisa el expediente e inspecciona el lote. El modo flexible también permite altas directas desde Suministros. La fecha de caducidad se interpreta hasta el final del día de Panamá.
5. En **Equipo y flota**, dirección asigna usuarios a la operación. Despacho registra el vehículo y su capacidad de carga en kg. Para una persona voluntaria con auto propio, crea su cuenta, asigna a la persona y registra el vehículo con un alias. Si además aporta suministros, registra el lote antes de la reserva.
6. En **Entregas**, despacho elige un origen y otro centro para un traslado o un destino con demanda pendiente para una entrega. Selecciona producto, cantidad, vehículo y responsable. El sistema descuenta los lotes vigentes que caducan primero y deja para el final los de duración indefinida. Comprueba peso, refrigeración, inventario disponible y asignaciones en curso dentro de la operación. La coordinación verifica la habilitación de quien conduce y los requisitos específicos de cada medio de transporte.
7. La persona asignada o despacho confirma la salida y después la llegada. Cancelar una reserva antes de salir devuelve el manifiesto al origen. El traslado sigue pendiente hasta que almacén confirma las unidades recibidas. Una diferencia exige anotar el motivo. La recepción valida caducidad y registra la cantidad perdida. El resultado incrementa la existencia del centro destino o la necesidad atendida en la comunidad.
8. El panel **GPS** permite solicitar [seguimiento voluntario](gps.md) por separado. Mantén la vista GPS y la pestaña visibles en el teléfono durante la transmisión. Las posiciones no confirman una recepción. Antes de cambiar el vehículo o responsable, finaliza la asignación, comprueba la revocación y pide una autorización nueva.
9. **Actividad** muestra los últimos 100 cambios disponibles con fecha, actor y versión. El archivo es definitivo y conserva los registros. Requiere cerrar los viajes y ofertas activos y desactiva el seguimiento.

### Ejemplo de conciliación

Si hay 50 litros en bodega y una comunidad requiere 40, al reservar 30 quedan 20 disponibles. Recibir 27 y justificar los otros 3 deja 13 pendientes. Esos 3 se registran como pérdida, sin volver al saldo disponible. Para un traslado entre centros la recepción suma 27 al inventario del destino.

## Actualización y concurrencia

Campo consulta el estado cada 20 segundos mientras la pestaña sigue visible. El servidor valida pertenencia y permisos para cada acción. Cada mutación lleva un identificador único y la versión conocida. Si otro operador guarda antes, se actualiza la vista y se pide revisar la acción. Ante un corte de red, actualiza y consulta Actividad antes de repetir una entrada. El servidor admite la repetición del mismo identificador con el mismo actor y contenido sin duplicar el efecto.

Los datos de Campo requieren conexión y persisten al acabar la sesión. Valida respaldo y recuperación, políticas de acceso, consentimiento, protección de datos y continuidad antes de ampliar el piloto. La disponibilidad de personas y vehículos se comprueba dentro de cada operación. Coordina manualmente si varias operaciones comparten la misma flota.

## Reportes viales de la comunidad

En **Red → Reportes viales** selecciona una localidad de la operación. Indica la demora observada en minutos, con un máximo de 180, si la vía está cerrada y una vigencia de 15, 30 o 60 minutos. Pueden informar administración, dirección, despacho, conductores, voluntarios y primera respuesta. Retira el aviso anterior para corregirlo.

Una segunda persona de administración, dirección o despacho con acceso a la operación debe comprobar el informe y aprobar su publicación. Quien lo creó no puede aprobarlo. Se publica por localidad la mayor demora vigente, con la hora y el indicador de cierre. La proyección pública excluye autores, identificadores de operación y coordenadas GPS. El autor o un responsable puede retirar el aviso. Los avisos vencidos dejan de publicarse y se eliminan en la limpieza después de 30 días.

Al vincular las fuentes, el ejercicio aplica esa espera a los viajes terrestres pertinentes. Para un cierre usa un mínimo de 30 minutos. Una localidad sin reportes tiene estado desconocido. Comprueba el tramo real con el equipo antes de despachar.

## Datos externos en el ejercicio

Abre **Estrategia → Clima, alertas y tránsito → Vincular al ejercicio**. La consulta de observaciones es pública y la vinculación es opcional por ejercicio. Se pueden ver las [fuentes, intervalos y límites](../feeds/README.md). El cliente consulta aproximadamente cada dos minutos y el servidor revisa la vinculación al abrir o actualizar el tablero cuando transcurren 120 segundos reales. El reloj acelerado del ejercicio no acelera la publicación de los proveedores.

- Lluvia, viento y tormentas cambian el tiempo según el medio de transporte. Los porcentajes son supuestos de simulación sobre hasta una hora de recorrido restante. Por cada medio se usa la mayor penalización aplicable entre origen y destino. Los intervalos ya incorporados se descuentan al recalcular.
- Una velocidad vial con confianza suficiente modifica los viajes terrestres cuando existe una muestra del proveedor. Un cierre comunicado por el servicio se aproxima con una espera. La estimación de frontera se aplica al seleccionar el cruce y usar un auto cuyo trayecto de ida termina en esa localidad.
- Sismos, inundaciones, tormentas tropicales e incendios pueden iniciar incidentes cerca de un punto de la red. Los radios y las duraciones son supuestos pedagógicos. Una actualización repetida del mismo aviso no dispara otro incidente en el mismo punto.
- Los datos vencidos no disparan efectos nuevos. Desvincular conserva los cambios ya aplicados. Para comparar una misma semilla sin variabilidad externa, deja el panel en **Solo consulta**.
- En las operaciones privadas los datos se presentan para consulta. Los cambios de estado requieren confirmación de usuarios autorizados. Verifica fuentes oficiales locales y condiciones de la ruta antes de decidir.
