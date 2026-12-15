# Centros, refugios y traslados en AidFlow

Abre una sesión nueva de **Red de Panamá** y entra al modo de estrategia. En **Centros y atención** selecciona la comunidad que solicita ayuda y el centro que responderá. El reloj, los vehículos, las brigadas, los suministros y el presupuesto son compartidos con las demás operaciones de esa sesión.

Los datos son ficticios. La simulación registra cantidades agregadas. Evita introducir nombres de pacientes, direcciones o información clínica. Los tiempos, costos y márgenes de conservación son parámetros de entrenamiento sin aplicación médica ni sanitaria real.

## Cómo se distribuye la capacidad

Un mismo punto puede tener almacén, hospital y refugio. Desde **Ajustar capacidad del centro** puedes asignar cero camas o cero plazas a los servicios que quieras desactivar. Los cambios en un centro mantienen intactas las capacidades de los demás.

| Recurso | Cuándo se ocupa | Cuándo se libera |
| --- | --- | --- |
| Almacén | Al recibir una donación o reservar el espacio para un traslado entrante | Al despachar o retirar existencias por pérdida durante un corte |
| Cama | Se reserva al enviar la ambulancia y pasa a ocupada al regresar | Al registrar la salida del centro |
| Plaza de refugio | Al confirmar la llegada de una persona | Al registrar su salida |

El almacén admite de 1 a 1.000.000 kg. Cada centro permite hasta 10.000 camas y 100.000 plazas. El sistema bloquea reducciones que dejarían fuera a personas, bienes o reservas ya comprometidos. Los lotes que caducan en el almacén siguen ocupando espacio físico.

## Ejercicio 1 · De Colón a Ciudad de Panamá

1. Con el reloj en pausa, elige **Colón** y **Ciudad de Panamá**. La demo comienza con dos solicitudes de traslado y veinte personas que buscan refugio en Colón. El centro de Panamá dispone de cuatro camas y veinticuatro plazas.
2. Selecciona una ambulancia, un chofer disponible y un socorrista del centro. Pulsa **Enviar ambulancia**. Una solicitud pasa a viaje asignado y queda una cama reservada. De las cuatro camas, tres siguen libres.
3. Avanza hasta la llegada a Colón. Se confirma la recogida y la atención de primeros auxilios del ejercicio. La cama sigue reservada. Un retraso del vehículo también retrasa el ingreso.
4. Avanza hasta el regreso al centro. La reserva pasa a ocupación. El historial muestra el recorrido, costo y hora del ingreso. Registra una salida para recuperar la cama.
5. En **Confirmar entrada al refugio**, registra la llegada de doce personas desde Colón. Quedan doce plazas en el centro y ocho solicitudes pendientes en la comunidad. Esta acción consigna una llegada ya ocurrida y no genera viajes de vehículos.

Cada viaje de traslado mueve una persona y cuenta con una ambulancia y dos integrantes de la brigada. Respeta los controles de acceso, turnos, disponibilidad, combustible, mantenimiento y presupuesto de la flota. El centro reserva una cama antes de salir. Una visita previa de primeros auxilios deja pendiente el traslado solicitado. Si ya se cubrió toda la demanda de atención, el viaje agrega el acompañamiento necesario.

En **Agregar solicitudes** puedes aumentar por separado la demanda de traslados y de refugio. Un evento que afecte una comunidad también puede generar solicitudes. La ocupación se gestiona con cantidades totales y las salidas se confirman manualmente.

## Ejercicio 2 · Las mismas seis horas de corte con tres resultados

Parte de sesiones nuevas e iguales y usa **Ciudad de Panamá**. En la demo hay 24 raciones frías en ese centro, 12 en Santiago y 12 en David. Los artículos refrigerados del catálogo personalizado conservan sus propios lotes. El generador de cada centro comienza desactivado y cuenta con cuatro horas de autonomía.

| Ensayo | Decisión antes de simular un corte de seis horas | Resultado al final de la sexta hora |
| --- | --- | --- |
| A | Mantener el respaldo desactivado | Se pierden las 24 raciones del centro a las dos horas |
| B | Activar el respaldo | El generador se agota a las cuatro horas. La pérdida se registra justo al cumplirse dos horas sin protección |
| C | Recargar dos horas por USD 20 y activar el respaldo | El centro conserva las 24 raciones y se agota la reserva del generador |

- El generador consume autonomía únicamente si está habilitado y falla la red. Admite hasta 72 horas. Cada hora añadida cuesta USD 10 del presupuesto de la sesión. El costo del generador queda separado del costo de flota.
- El corte manual dura entre 1 y 168 horas simuladas. Puedes restablecer la red antes de tiempo. Los eventos sobre un centro también pueden interrumpir su suministro eléctrico.
- Si falta energía, se bloquean las nuevas donaciones y salidas refrigeradas del centro y los nuevos traslados refrigerados hacia él. Los demás artículos siguen sus reglas normales. El transporte de bienes fríos requiere además un vehículo con refrigeración.
- Durante las primeras dos horas sin protección, una carga refrigerada que ya estaba en camino puede entrar y quedar retenida. Al alcanzar el límite se retiran las existencias refrigeradas vigentes de ese centro. Mientras continúe el corte sin protección, las nuevas llegadas refrigeradas se contabilizan como pérdidas del viaje. Recuperar la energía permite recibir y despachar de nuevo. Las bajas anteriores quedan registradas.

## Comprobar el balance

Abre **Resultados**. La fila de cada recurso distingue entregas confirmadas, existencias vigentes en centros, vencidos que siguen en el almacén, carga en tránsito y pérdidas. El desglose por destino separa vencimiento en almacén, vencimiento en ruta, pérdida de refrigeración en el centro y falta de frío al llegar. Si un mismo lote llega vencido a un centro sin energía, solo se cuenta una vez, como vencimiento en ruta.

Para comprobar la conservación, suma inventario inicial y donaciones externas por artículo. Compara ese total con lo entregado más lo vigente en centros, lo vencido en almacén, lo que sigue en camino y las pérdidas. Un traslado entre centros cambia la ubicación del lote y mantiene el total de la red.
