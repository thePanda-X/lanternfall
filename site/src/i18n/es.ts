// Spanish (Spain). Terms follow content/lang/es/GLOSSARY.md (Vigía, la Estática, la forja,
// baliza, el Faro...). The player is addressed gender-neutrally, as in the game.
import type { Dict } from "./en";

export const es: Dict = {
  htmlLang: "es-ES",
  ogLocale: "es_ES",
  meta: {
    title: "Lanternfall: aprende Rust reencendiendo un archipiélago pixel art",
    description:
      "Una aventura pixel art acogedora para programadores. Escribe Rust de verdad, compilado por el compilador de verdad, para reencender las balizas de un archipiélago a oscuras. Gratis para Windows, macOS y Linux.",
  },
  nav: {
    skip: "Saltar al contenido",
    story: "Historia",
    forge: "La forja",
    learn: "Qué aprendes",
    editor: "Editor",
    download: "Descargar",
    language: "Idioma",
    progress: "Balizas encendidas",
  },
  sound: { on: "Sonido activado. Desactivar", off: "Sonido desactivado. Activar" },
  hero: {
    tagline: "Vuelve a encender las islas. Aprende Rust.",
    intro:
      "Una aventura pixel art acogedora para quien ya programa en otro lenguaje. Cada puzle es Rust de verdad, compilado por el compilador de verdad en tu propio ordenador.",
    cta: "Descargar gratis",
    platforms: "Windows · macOS · Linux",
    watch: "Mira cómo se juega",
  },
  premise: {
    heading: "La noche en que se apagaron las luces",
    beats: [
      {
        title: "Las balizas se apagaron",
        body: "La Red de Linternas unía cada isla del archipiélago con el gran Faro del centro. Hasta que una criatura de tormenta hecha de puro ruido, **la Estática**, distorsionó todas las señales. Una a una, las balizas se apagaron.",
      },
      {
        title: "Despiertas en la Costa del Naufragio",
        body: "Tu barca está hecha pedazos. La orilla está en silencio, salvo por un pequeño cangrejo de relojería que refunfuña ante una linterna rota. Se llama **Ferrous**.",
      },
      {
        title: "Sé sus manos",
        body: "Ferrous sabe leer *Rust*, la lengua de las máquinas, pero tiene las pinzas oxidadas. Así que el código lo escribes tú. Cada solución cambia el mundo: un puente baja, un engranaje gira, una baliza se vuelve a encender.",
      },
    ],
  },
  forge: {
    heading: "Rust de verdad. Compilador de verdad. Un cangrejo paciente.",
    body: "Cada línea que escribes la compila tu propio `rustc`. Los errores aparecen tal y como los imprime el compilador (aprender a leerlos merece la pena) y Ferrous te los traduce en consejos claros.",
    chapter: "Capítulo 2: Propiedad y préstamos",
    challenge: "Aduana: la linterna de latón",
    run: "Ejecutar",
    rejected: "[X] La forja ha rechazado tu código: 1 error.",
    ferrous:
      "Ese valor se ha *movido*: su propiedad se fue a otra parte, así que el nombre antiguo ya no se puede usar. O lo tomas prestado con `&` en vez de moverlo, o haces una copia explícita con `.clone()`.",
    perfect: "[OK] ¡Perfecto, es justo la salida correcta!",
    relit: "Una baliza vuelve a parpadear.",
    code: {
      value: "linterna de latón",
      line1: "Aún tengo mi {lantern}",
      line2: "El Guardián tiene la {gift}",
    },
    replay: "Repetir",
    pause: "Pausa",
    play: "Reproducir",
  },
  learn: {
    heading: "Qué vas a aprender",
    body: "Rápido por lo básico, despacio donde Rust es realmente nuevo. Cada capítulo construye una pieza de un único proyecto real.",
    items: [
      { title: "Lo básico", body: "Variables, funciones y `println!`, al ritmo de alguien que ya programa." },
      { title: "Datos y flujo de control", body: "Tipos, bucles, `if` como expresión y tu primer `match`." },
      { title: "Propiedad y préstamos", body: "La gran idea: un solo dueño, `&` y `&mut`, y por qué nada se libera dos veces." },
      { title: "Structs y enums", body: "Modela tus datos y deja que el pattern matching haga el trabajo." },
      { title: "Option, Result y errores", body: "Sin nulos ni excepciones: los errores son valores y `?` los propaga." },
      { title: "Colecciones e iteradores", body: "`Vec`, `HashMap` y cadenas de `map`, `filter` y `collect`." },
      { title: "Traits, genéricos y módulos", body: "Comportamiento compartido, código reutilizable y un crate ordenado." },
      { title: "Parseo y protocolos", body: "Convierte texto en el que no puedes confiar en tipos, y rechaza lo que no encaja." },
      { title: "Concurrencia", body: "Hilos, canales y `Arc<Mutex<T>>`, con el compilador cubriéndote las espaldas." },
      { title: "Redes", body: "El final: construyes tu propio servidor TCP concurrente y los clientes que hablan con él." },
    ],
    more: "…y algo más después. No te lo vamos a destripar.",
  },
  editor: {
    heading: "Un editor que crece contigo",
    body: "Escribes cada línea en el editor del propio juego: resaltado de sintaxis, deshacer, sangría automática y comentarios de línea desde el primer minuto. A medida que reenciendes balizas, Ferrous añade herramientas nuevas a tu banco de trabajo.",
    vim: {
      title: "Modo vim, desde el principio",
      body: "Operadores, movimientos, objetos de texto, registros, búsqueda, repetición con `.` y `:w`. Pulsa F2 en el editor cuando quieras.",
    },
    unlocked: "Desbloqueadas en las primeras islas",
    upgrades: [
      { id: "auto_pairs", name: "Parejas de Paréntesis", body: "Al escribir ( [ { o \" se añade su pareja de cierre, y la pareja del paréntesis se ilumina." },
      { id: "error_lens", name: "Lupa de Errores", body: "Los mensajes del compilador aparecen al final de la línea a la que se refieren." },
      { id: "completion", name: "Autocompletado de Palabras", body: "Palabras clave, elementos de std y tus propios nombres, mientras escribes." },
      { id: "live_check", name: "Servidor de Lenguaje Linterna", body: "Revisa tu código en segundo plano y marca los problemas antes de que pulses Ejecutar." },
    ],
    locked: "Aún a oscuras",
    lockedBody: "Sigue encendiendo balizas.",
    lockedCount: "Otras 9 herramientas esperan mar adentro.",
  },
  devs: {
    heading: "Hecho para programadores",
    body: "Ya sabes un lenguaje, así que Lanternfall se salta el «qué es una variable» y dedica su tiempo a lo que de verdad es nuevo en Rust. Las lecciones comparan Rust con lo que ya conoces.",
    compare: "Comparar con",
    caption: {
      python: "En Python, `a` y `b` apuntan a la misma lista. Rust no hace ninguna de las dos cosas: exactamente una variable es dueña del valor.",
      javascript: "En JavaScript, `a` y `b` apuntan al mismo array. Rust no hace ninguna de las dos cosas: exactamente una variable es dueña del valor.",
      cpp: "En C++, esto copia la cadena sin avisar. Rust no hace ninguna de las dos cosas: exactamente una variable es dueña del valor.",
    },
    comments: {
      share: "los dos nombres comparten una lista",
      shareArray: "los dos nombres comparten un array",
      copy: "una copia silenciosa",
      fine: "sin problema",
      moves: "la propiedad pasa a b",
      error: "error[E0382]",
    },
    facts: [
      { value: "50", label: "retos de programación" },
      { value: "11", label: "islas que reencender" },
      { value: "15–25 h", label: "para terminarlo, más o menos" },
      { value: "3", label: "idiomas: English, Español, Português" },
    ],
  },
  gallery: {
    heading: "Más de cerca",
    shots: {
      explore_wreck_shore: "La Costa del Naufragio, donde empieza todo. Ferrous tiene algo que contarte.",
      coding_error: "La pantalla de código: la lección a la izquierda, tu código a la derecha, y debajo el compilador y Ferrous.",
      dialogue: "En cada isla hay gente con problemas que, en secreto, son retos de programación.",
      unlock: "Resuelve retos y Ferrous añadirá herramientas nuevas a tu editor.",
      explore_tidewater: "Pleamar, la segunda isla.",
      title: "La pantalla de título. El Faro sigue a oscuras.",
    },
    close: "Cerrar",
    prev: "Captura anterior",
    next: "Captura siguiente",
  },
  download: {
    heading: "Enciende tu primera baliza",
    body: "Lanternfall es gratis. Instala Rust, instala el juego y Ferrous te estará esperando en la orilla.",
    steps: [
      {
        title: "Instala Rust",
        body: "Lanternfall compila tu código con el compilador real de Rust (1.85 o posterior), así que lo necesitas primero. Consíguelo en [rustup.rs](https://rustup.rs): las opciones por defecto valen. En Windows, deja que instale las Visual Studio C++ Build Tools cuando te lo pida.",
      },
      { title: "Instala Lanternfall", body: "Descarga el instalador para tu sistema y ejecútalo." },
      { title: "Juega", body: "La pantalla de título comprueba tu instalación de Rust y te guía si falta algo." },
    ],
    loading: "Buscando la última versión…",
    cta: "Descargar para {os}",
    version: "Versión {version}",
    other: "Otros sistemas y versiones portables",
    allReleases: "Todas las versiones en GitHub",
    notYet: "La primera versión está casi lista. Sigue el proyecto en GitHub para enterarte cuando salga.",
    notYetCta: "Seguir en GitHub",
    unavailable: "Ahora mismo no se puede contactar con GitHub. Las descargas están en la página de versiones.",
    kinds: {
      "windows-setup": "Instalador de Windows",
      "windows-zip": "Windows, portable (.zip)",
      "macos-dmg": "Imagen de disco de macOS (Apple Silicon e Intel)",
      "macos-zip": "App de macOS (.zip)",
      "linux-appimage": "AppImage de Linux",
      "linux-tar": "Linux, portable (.tar.gz)",
    },
    mobile: "Lanternfall funciona en Windows, macOS y Linux. Envía esta página a tu ordenador:",
    share: "Compartir enlace",
    copy: "Copiar enlace",
    copied: "Enlace copiado",
    warnings: {
      summary: "¿Te sale «editor desconocido» o «no se puede abrir»?",
      body: "Lanternfall todavía no está firmado con un certificado de pago, así que tu sistema puede avisarte la primera vez.",
      windows: "**Windows:** pulsa *Más información* y luego *Ejecutar de todas formas*.",
      macos: "**macOS:** ábrelo una vez y cierra el aviso; después ve a *Ajustes del Sistema → Privacidad y seguridad* y pulsa *Abrir igualmente*.",
      linux: "**Linux:** haz ejecutable la AppImage (`chmod +x`) y ejecútala.",
    },
    requirements: {
      title: "Requisitos",
      items: [
        "Windows 10/11 (64 bits), macOS 11 o posterior (Apple Silicon o Intel) o Linux de 64 bits con X11 o XWayland",
        "Rust 1.85 o posterior, instalado con rustup",
        "Gráficos OpenGL 2.1, pantalla de 1280×720, teclado y ratón",
      ],
    },
  },
  faq: {
    heading: "Preguntas",
    items: [
      {
        q: "¿De verdad es gratis?",
        a: "Sí. Sin anuncios, sin cuenta y sin nada que comprar. El código del juego es libre (MIT o Apache-2.0); el arte, la música y la historia son © Panda Studios.",
      },
      {
        q: "¿Necesito saber programar?",
        a: "Un poco. Lanternfall es para quien ya sabe escribir programas sencillos en otro lenguaje: Python, JavaScript, C#, Java, C++, Go… No necesitas saber nada de Rust. Para eso está el juego.",
      },
      {
        q: "¿Cuánto dura?",
        a: "Entre 15 y 25 horas, más o menos: 50 retos repartidos en 11 islas. Depende de cuánto Rust sepas ya.",
      },
      {
        q: "¿Necesita conexión a internet?",
        a: "No. Tu código se compila y se ejecuta en tu propio ordenador, y no hay telemetría. La única petición de red es una comprobación opcional de versiones nuevas al arrancar; puedes desactivarla en los Ajustes.",
      },
      {
        q: "¿Cómo funcionan las actualizaciones?",
        a: "Cuando sale una versión nueva, la pantalla de título te avisa. Descárgala e instálala encima de la anterior: tus partidas se conservan.",
      },
      {
        q: "¿En qué idiomas está?",
        a: "Inglés, español (España) y portugués de Brasil: historia, lecciones, retos e interfaz. Puedes cambiarlo cuando quieras. Los identificadores del código siguen en inglés, como en el Rust del mundo real.",
      },
      {
        q: "¿Puedo jugar en el móvil o la tableta?",
        a: "No. Vas a escribir código de verdad para un compilador de verdad, así que Lanternfall necesita Windows, macOS o Linux.",
      },
    ],
  },
  footer: {
    madeBy: "Lanternfall es un juego de Panda Studios.",
    source: "Código fuente",
    changelog: "Novedades",
    bugs: "Informar de un error",
    licence: "Código: MIT o Apache-2.0. Arte, música e historia © 2026 Panda Studios.",
  },
  ferrous: {
    label: "Ferrous, el cangrejo de relojería",
    lines: {
      top: "¡Oh! Una visita. Cuidado con los restos del naufragio.",
      story: "Oxidadas. Las dos pinzas. No preguntes.",
      forge: "El compilador refunfuña, yo traduzco, tú lo arreglas. ¡Trabajo en equipo!",
      learn: "Iremos rápido por lo fácil. Prometido.",
      editor: "No paro de trastear con tu banco de trabajo. Ya verás.",
      devs: "¿Ya sabes Python? Bien. Rust te sorprenderá igualmente.",
      gallery: "¡Ese soy yo! Por mi lado bueno.",
      download: "Cuando quieras, Vigía.",
    },
    click: ["*clic-clic feliz*", "Cuidado, soy maquinaria delicada.", "¡Clic-clac!", "Eso me hace cosquillas en los engranajes."],
  },
};
