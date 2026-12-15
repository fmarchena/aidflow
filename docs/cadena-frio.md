# Puntos, despachos y cadena de frío

## Prueba en Estrategia

En una sesión nueva de la Red de Panamá, abre **Puntos y cadena de frío**.

1. Selecciona Colón como punto. Define 10 minutos de descarga y 4 kg de frío. Mantén las dos horas iguales para recibir durante todo el día. Pulsa **Aplicar al punto**.
2. En Camión 01, elige refrigeración activa, 120 minutos de autonomía y 10 de reserva. Pulsa **Aplicar al vehículo**. La selección del punto y la del vehículo son independientes.
3. Pulsa **Preparar envío frío**. Comprueba las ocho raciones de 500 g, el origen en Ciudad de Panamá y la demanda en Colón. Desactiva **Activar reloj al salir** e inicia el viaje.
4. Abre el panel y pulsa **Simular demora +60 min**. Avanza con **Siguiente hito** hasta que llegue. En el escenario inicial de 72 km, el plan consume 92 minutos con reserva. Con la demora, la descarga supera la autonomía. Las ocho unidades quedan fuera del saldo entregado y se contabilizan como merma del ejercicio.
5. Repite en una sesión nueva, sin demora. Comprueba que baja la demanda. También puedes reducir la cámara a 3 kg para comprobar el bloqueo antes de salir.

Las cifras del ejercicio son ficticias. Cada vehículo puede llevar un contenedor pasivo. La opción activa requiere refrigeración. Si el vehículo refrigerado sigue con sus ajustes iniciales se asumen 24 horas de autonomía y 30 minutos de reserva. Al guardar un punto se aplican sus horarios y su límite de frío. El cálculo incluye espera, carga, recorrido, demoras previstas, descarga y reserva. La entrega se evalúa al arribo usando el tiempo previsto de descarga. El ejercicio modela autonomía y pérdida de disponibilidad, sin estimar la temperatura física dentro del embalaje. Los cortes de energía y el combustible del generador se manejan en el panel de atención y energía.

## Preparar Campo

1. Crea los centros y destinos en **Red**. En **Suministros**, indica si el producto exige frío y su peso por unidad. Usa la denominación y unidad de la ficha que acompaña al producto.
2. En **Puntos y frío**, administración o gestión configura cada punto. Indica función, estado operativo, accesos disponibles, instrucciones internas sin información personal, horario, puestos simultáneos de descarga, duración, capacidad total, parte refrigerada, temperatura de consigna y minutos de energía de respaldo declarados. El horario usa Panamá (UTC−5), admite turnos nocturnos y representa 24 horas cuando ambas horas coinciden.
3. Guarda la ficha de cada producto refrigerado. Registra documento de referencia, límites en °C, intervalo máximo entre lecturas y días mínimos de vida útil restantes. El rango es inclusivo. La aplicación conserva décimas de grado. Verifica el protocolo vigente del producto, las condiciones de transporte y la compatibilidad de la cámara antes de guardar.
4. Almacén registra lote, cantidad y vencimiento. Para frío exige identificador del instrumento, lectura de ingreso y almacenamiento compatible. En una donación también se exige la inspección de recepción. Una entrada fuera de especificación queda bloqueada. Documenta y gestiona el lote físicamente según el protocolo de tu organización. Rechaza una oferta con el motivo correspondiente cuando proceda.
5. Configura demanda y asigna personal y vehículo. Los perfiles de ambos puntos son obligatorios para envíos refrigerados. Los despachos de productos a temperatura ambiente conservan compatibilidad con los puntos aún sin configurar.

## Despachar y recibir

**Entregas** registra una guía única por operación, bultos, custodio, vehículo, hora prevista de salida, carga previa, viaje y contingencia. Verifica el tiempo sugerido. Las distancias entre localidades usan el catálogo de carreteras cuando existe ruta y una línea recta como aproximación en los demás casos. El cálculo propone 45 km/h en tierra, 20 en agua y 180 por aire. Ajusta esos minutos al recorrido, las paradas y las condiciones verificadas.

- La reserva conserva espacio en el origen hasta salir y aparta capacidad en destino. La ocupación incluye el inventario y la carga entrante. El destino reserva puesto desde la llegada estimada hasta el fin de descarga más el margen. El servidor vuelve a comprobar horarios y disponibilidad al confirmar la salida. Los puntos y fichas con envíos en curso quedan protegidos contra cambios.
- Se priorizan los lotes que vencen primero entre los que conservan vida útil suficiente al terminar la descarga con reserva. Para frío registra además precinto, instrumento y autonomía documentada. La protección debe cubrir carga, viaje, descarga y contingencia. El tiempo de respaldo de la cámara es informativo y no amplía la autonomía del transporte.
- Al salir registra los extremos de temperatura e integridad del precinto. Durante el trayecto anota los controles del registrador. El servidor conserva fecha, responsable y valores. Si falta la lectura de llegada, marca la opción correspondiente. La hora de la última lectura permite mostrar el próximo control. Los avisos por intervalo y autonomía se evalúan al registrar un control o llegada.
- Una desviación, precinto alterado, lectura tardía, ausencia de evidencia al llegar, autonomía agotada, llegada fuera de horario o vida útil comprometida impiden acreditar automáticamente la carga fría. Una medición posterior dentro de rango conserva las alertas anteriores. El seguimiento del donante indica la cantidad bajo revisión, sin divulgar responsables, instrumentos, instrucciones de acceso ni datos del dictamen.
- Al llegar, una persona de gestión o administración distinta del operador registra la referencia del dictamen técnico y su resultado. Solo una liberación permite acreditar unidades vigentes. Con **No liberar**, la recepción exige cero y un motivo. La diferencia queda en la conciliación y la demanda sigue pendiente. El cierre en la aplicación no ordena destruir la carga. Las decisiones técnicas requieren una persona competente y documentación externa.

## Alcance y referencias

Los controles de Campo admiten [sensores ambientales intercambiables](sensores.md) y mantienen las comprobaciones manuales de integridad y recepción. El GPS no mide temperatura. La aplicación modela una zona térmica por punto y un producto por guía. La pasarela de referencia depende de anuncios Bluetooth y conectividad. La validación del embalaje, el registro continuo certificado, la calibración y la autorización sanitaria requieren verificación independiente. Para material regulado, la organización responsable debe verificar los requisitos del país y la autorización del personal.

- Para el acceso de vehículos, el flujo físico, la planificación de recepción y la documentación del despacho se consultaron las guías del Logistics Cluster sobre [selección del sitio](https://log.logcluster.org/es/seleccion-del-lugar-e-infraestructura) y [flujo de mercancías](https://log.logcluster.org/es/flujo-de-mercancias).
- La distinción entre vehículo refrigerado y contenedor con autonomía limitada sigue las guías de [transporte activo](https://log.logcluster.org/es/transporte-activo-de-la-cadena-de-frio) y [transporte pasivo](https://log.logcluster.org/es/transporte-pasivo-de-cadena-de-frio).
- Para productos farmacéuticos sensibles al tiempo y la temperatura se consultó la [guía de la OMS, anexo 9](https://www.who.int/publications/m/item/trs961-annex9-modelguidanceforstoragetransport/). La separación preventiva y la revisión documentada toman como referencia el [manejo de incidencias de temperatura para vacunas de los CDC](https://www.cdc.gov/pinkbook/hcp/table-of-contents/chapter-5-vaccine-storage-and-handling.html). Los rangos, intervalos y decisiones de aptitud dependen del producto y su protocolo.
