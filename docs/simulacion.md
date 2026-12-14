# Laboratorio de distribución

La primera sesión muestra **Red de Panamá**. Sigue la [guía de logística](logistica.md) para practicar compras, refrigeración, transporte y entregas en Panamá o entre países.

Para probar el reparto simplificado, abre **Catálogos** e importa [Operación Montaña](montana.json). Usa únicamente datos ficticios. Cada cambio válido actualiza la previsión del primer envío y el borrador en este navegador. La sesión en curso conserva sus movimientos. Puedes descargar varios borradores como JSON y volver a cargarlos. El CSV de Actividad registra los movimientos de una sesión.

## Refugio comunitario

Abre **Catálogos → Probar refugio** o importa [refugio.json](refugio.json). La plantilla usa la fecha actual de Panamá. El archivo usa fechas fijas para poder repetir el ejercicio. El reloj del escenario avanza manualmente. Las sesiones duran 24 horas reales.

1. Abre **Alimentos → Lotes** en la vista previa. El inventario total es de 90 cajas. Diez ya vencieron y otras quince vencen mañana. Con dos días de vigencia mínima quedan 65 disponibles. La salida se compone de 35 cajas que vencen en tres días, 20 en catorce días y 10 configuradas sin caducidad.
2. Cambia el margen a cero. Ahora puedes despachar 80 cajas. Restablece el margen a dos días e inicia la simulación. **Retirar vencidos** registra la baja de 10 cajas. Los lotes vencidos quedan excluidos aunque no los retires.
3. Despacha los alimentos. Abre **Acompañamiento** mientras la entrega sigue en camino. Cuatro personas con tres horas de turno aportan 12 horas. El reparto por menor cobertura asigna 5 horas a El Valle, 2 a Santa Rosa y 5 a Río Claro. Al confirmar el trabajo, la cobertura de acompañamiento sube de 4 a 16 horas de las 32 solicitadas.
4. Confirma las entregas y horas pendientes. **Avanzar un día** revisa las caducidades y abre el siguiente turno. Las entregas confirmadas se conservan. El historial y el CSV incluyen la fecha del escenario y el detalle de las salidas por lote.

### Fechas y lotes

En **Recursos**, define el total físico y agrega hasta 12 fechas de caducidad distintas por producto. El total incluye las cantidades de esos lotes. El saldo sin fecha se modela como producto sin caducidad y sale al final. Si quitas una fecha del borrador sin reducir el total, su cantidad pasa a ese saldo. Para productos perecederos, registra la fecha de todas las unidades. En la operación, las donaciones de un mismo recurso y fecha se agrupan. Se rechazan las donaciones ya vencidas.

La vigencia mínima va de 0 a 30 días. Un lote es elegible cuando los días hasta su caducidad son iguales o superiores al mínimo, incluso el día de vencimiento si el margen es cero. El panel destaca los lotes utilizables que vencen en siete días o menos. Se aplica la reserva al saldo elegible y se utiliza primero el lote elegible que vence antes. Estas reglas son supuestos del ejercicio y no certifican la aptitud de productos reales.

### Apoyo humano

En **Recursos → Agregar**, elige una especialidad de apoyo y registra la demanda total y las horas ya atendidas por comunidad. En **Brigadas → Agregar**, selecciona la misma especialidad e indica cuántas personas participan y sus horas de turno. Puedes asignar horarios de 1 a 12 horas por persona y día. La disponibilidad se suma entre las brigadas activas de la especialidad. Hay un recurso por especialidad para evitar duplicar horas.

Se admiten refugio, acompañamiento, tutoría e interpretación. Cada especialidad puede atender comunidades accesibles en paralelo con las demás y con el transporte de productos. La reserva de inventario y los límites de carga solo se aplican a bienes físicos. Se descuentan horas al asignarlas y se reconoce la cobertura al confirmar la atención. La copia del progreso conserva las horas ya asignadas para ese día. Las horas libres no se acumulan de un día a otro.

## Operación Montaña

1. Selecciona Agua potable. Hay 400 L en el almacén y la reserva es del 20 %. La única camioneta activa puede hacer dos viajes de 100 kg cada uno. Un litro pesa 1 kg en este ejercicio. La flota limita la salida a 200 L.
2. Santa Rosa tiene el acceso cerrado. Su demanda sigue en el total. Con el método de urgencia, Río Claro recibe 41 L y Los Altos 159 L. La cobertura global pasa del 26 % al 41 % al confirmar las entregas.
3. Activa el camión y vuelve a mirar la previsión. Se pueden enviar 320 L. Cambia a turnos iguales para observar cómo cambia la distribución entre comunidades.
4. Inicia una simulación y revisa el envío. Las entregas en camino aún cuentan como pendientes. Al confirmar la última recepción queda libre la flota.
5. En **Cargar escenario** puedes copiar la configuración inicial, cargar otra plantilla o partir del progreso actual si ya confirmaste todos los envíos y asignaciones. La copia incorpora existencias, necesidades y entregas confirmadas. Al iniciarla se abre un historial nuevo. En Operaciones, el botón con el nombre del escenario permite retomar las diez sesiones recientes del navegador que sigan vigentes.

## Catálogos

| Catálogo | Registros | Parámetros |
| --- | --- | --- |
| Comunidades | 1 a 8 | Población de 1 a 100 000, prioridad de 1 a 5, espera de 0 a 720 horas y ruta abierta o cerrada |
| Recursos | 1 a 10 | Productos con unidad, peso de 1 a 100 000 g, inventario de 0 a 10 000 y demanda total por comunidad de 0 a 10 000. Lo recibido debe estar entre cero y la demanda. El apoyo humano se mide en horas |
| Centros de acopio | 0 a 12 | Disponibilidad y capacidad de preparación de 1 a 100 000 kg por envío |
| Vehículos | 0 a 12 | Disponibilidad, carga de 1 a 30 000 kg por viaje y de 1 a 20 viajes por envío |
| Brigadas | 0 a 12 | Disponibilidad, de 1 a 500 personas y de 1 a 1 000 kg por persona y envío en logística o de 1 a 12 horas diarias por persona en apoyo |

Los nombres son únicos dentro de cada catálogo, sin distinguir mayúsculas. Cada envío físico mueve un recurso. Se toma el menor límite entre inventario apto para el ejercicio tras reservar del 0 al 100 %, demanda accesible pendiente, capacidad de centros activos, brigadas activas y carga de vehículos disponibles. El peso se convierte a unidades enteras. Se redondea hacia abajo por viaje para que un bulto quepa completo en un vehículo. La reserva se recalcula sobre el saldo al preparar cada envío. Los centros comparten un inventario y el mapa representa una región ficticia. Los tiempos de espera son parámetros del escenario. El modelo no estima rutas, duración real ni gastos.

## Reparto

El motor asigna una unidad por iteración. Considera comunidades accesibles con demanda pendiente. Gana el valor más bajo según el método elegido y los empates siguen el orden del catálogo. Para el cálculo, las unidades recibidas incluyen las asignadas en las iteraciones anteriores de ese envío.

| Método | Valor que se compara |
| --- | --- |
| Menor cobertura | Unidades recibidas / demanda total |
| Urgencia y espera | Unidades recibidas / (demanda × prioridad × (24 + horas de espera)) |
| Por habitante | Unidades recibidas / población |
| Turnos iguales | Unidades asignadas en el envío actual |

La cobertura regional divide lo recibido entre la demanda de todas las comunidades para ese recurso. Las cifras se muestran en porcentajes enteros redondeados hacia abajo. Si no existe demanda se considera cubierta. La simulación sirve para practicar y discutir criterios de distribución con datos ficticios.

## API

Todas las rutas usan el prefijo `/api/aidflow`. `GET /templates` devuelve cinco configuraciones. `POST /preview` valida y calcula sin crear sesión. `POST /simulations` acepta la misma configuración e inicia una sesión de 24 horas. Cada posición de las listas `need` y `received` corresponde a la comunidad en esa posición del catálogo. El tamaño máximo del JSON es 32 KiB.

```sh
curl -fsS http://localhost:8000/api/aidflow/preview \
  -H 'Content-Type: application/json' --data-binary @docs/montana.json
```

La configuración inicial de cada sesión permanece fija. El servidor guarda el estado y los movimientos en PostgreSQL. Las ediciones previas a iniciar la sesión quedan en el navegador. Exportar la configuración excluye el identificador de acceso y el historial. Las pestañas del mismo perfil comparten sesión.
