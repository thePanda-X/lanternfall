// Brazilian Portuguese. Terms follow content/lang/pt-BR/GLOSSARY.md (Vigia, a Estática,
// a forja, baliza, o Farol...). The player is addressed gender-neutrally, as in the game.
import type { Dict } from "./en";

export const ptBr: Dict = {
  htmlLang: "pt-BR",
  ogLocale: "pt_BR",
  meta: {
    title: "Lanternfall: aprenda Rust reacendendo um arquipélago em pixel art",
    description:
      "Uma aventura aconchegante em pixel art para programadores. Escreva Rust de verdade, compilado pelo compilador de verdade, para reacender as balizas de um arquipélago no escuro. Grátis para Windows, macOS e Linux.",
  },
  nav: {
    skip: "Pular para o conteúdo",
    story: "História",
    forge: "A forja",
    learn: "O que você aprende",
    editor: "Editor",
    download: "Baixar",
    language: "Idioma",
    progress: "Balizas reacesas",
  },
  sound: { on: "Som ligado. Desligar", off: "Som desligado. Ligar" },
  hero: {
    tagline: "Reacenda as ilhas. Aprenda Rust.",
    intro:
      "Uma aventura aconchegante em pixel art para quem já programa em outra linguagem. Cada quebra-cabeça é Rust de verdade, compilado pelo compilador de verdade no seu próprio computador.",
    cta: "Baixar grátis",
    platforms: "Windows · macOS · Linux",
    watch: "Veja como se joga",
  },
  premise: {
    heading: "A noite em que as luzes se apagaram",
    beats: [
      {
        title: "As balizas se apagaram",
        body: "A Rede de Lanternas ligava cada ilha do arquipélago ao grande Farol no centro. Até que uma criatura de tempestade feita de puro ruído, **a Estática**, embaralhou todos os sinais. Uma a uma, as balizas se apagaram.",
      },
      {
        title: "Você acorda na Costa do Naufrágio",
        body: "Seu barco está em pedaços. A praia está em silêncio, exceto por um pequeno caranguejo mecânico resmungando diante de uma lanterna quebrada. O nome dele é **Ferrous**.",
      },
      {
        title: "Seja as mãos dele",
        body: "Ferrous sabe ler *Rust*, a língua das máquinas, mas as garras dele estão enferrujadas. Então quem escreve o código é você. Cada solução muda o mundo: uma ponte desce, uma engrenagem gira, uma baliza volta a acender.",
      },
    ],
  },
  forge: {
    heading: "Rust de verdade. Compilador de verdade. Um caranguejo paciente.",
    body: "Cada linha que você escreve é compilada pelo seu próprio `rustc`. Os erros aparecem exatamente como o compilador os imprime (aprender a lê-los vale a pena), e Ferrous os traduz em conselhos claros.",
    chapter: "Capítulo 2: Posse e Empréstimo",
    challenge: "Alfândega: A Lanterna de Latão",
    run: "Executar",
    rejected: "[X] A forja rejeitou o seu código: 1 erro.",
    ferrous:
      "Esse valor foi *movido*: a posse dele foi para outro lugar, então o nome antigo não pode mais ser usado. Pegue emprestado com `&` em vez de mover, ou faça uma cópia explícita com `.clone()`.",
    perfect: "[OK] Perfeito -- é exatamente a saída certa!",
    relit: "Uma baliza volta a piscar.",
    code: {
      value: "lanterna de latão",
      line1: "Ainda tenho minha {lantern}",
      line2: "O Guardião tem a {gift}",
    },
    replay: "Repetir",
    pause: "Pausar",
    play: "Reproduzir",
  },
  learn: {
    heading: "O que você vai aprender",
    body: "Rápido pelo básico, devagar onde Rust é realmente novo. Cada capítulo constrói uma peça de um único projeto real.",
    items: [
      { title: "O básico", body: "Variáveis, funções e `println!`, no ritmo de quem já programa." },
      { title: "Dados e controle de fluxo", body: "Tipos, laços, `if` como expressão e o seu primeiro `match`." },
      { title: "Posse e empréstimo", body: "A grande ideia: um único dono, `&` e `&mut`, e por que nada é liberado duas vezes." },
      { title: "Structs e enums", body: "Modele seus dados e deixe o pattern matching fazer o trabalho." },
      { title: "Option, Result e erros", body: "Sem nulos nem exceções: erros são valores, e o `?` os repassa." },
      { title: "Coleções e iteradores", body: "`Vec`, `HashMap` e cadeias de `map`, `filter` e `collect`." },
      { title: "Traits, genéricos e módulos", body: "Comportamento compartilhado, código reutilizável e um crate organizado." },
      { title: "Parsing e protocolos", body: "Transforme texto não confiável em tipos, e rejeite o que não se encaixa." },
      { title: "Concorrência", body: "Threads, canais e `Arc<Mutex<T>>`, com o compilador cuidando de você." },
      { title: "Redes", body: "O final: você constrói seu próprio servidor TCP concorrente e os clientes que falam com ele." },
    ],
    more: "…e mais um pouco depois disso. Sem spoilers.",
  },
  editor: {
    heading: "Um editor que cresce com você",
    body: "Você escreve cada linha no editor do próprio jogo: realce de sintaxe, desfazer, indentação automática e comentários de linha desde o primeiro minuto. Conforme você reacende balizas, Ferrous instala ferramentas novas na sua bancada.",
    vim: {
      title: "Modo vim, desde o começo",
      body: "Operadores, movimentos, objetos de texto, registradores, busca, repetição com `.` e `:w`. Aperte F2 no editor quando quiser.",
    },
    unlocked: "Desbloqueadas nas primeiras ilhas",
    upgrades: [
      { id: "auto_pairs", name: "Pares de Parênteses", body: "Digitar ( [ { ou \" adiciona o par de fechamento, e o par do parêntese se acende." },
      { id: "error_lens", name: "Lupa de Erros", body: "As mensagens do compilador aparecem no fim da linha a que se referem." },
      { id: "completion", name: "Autocompletar Palavras", body: "Palavras-chave, itens da std e os seus próprios nomes, enquanto você digita." },
      { id: "live_check", name: "Servidor de Linguagem Lanterna", body: "Verifica seu código em segundo plano e marca os problemas antes de você apertar Executar." },
    ],
    locked: "Ainda no escuro",
    lockedBody: "Continue reacendendo balizas.",
    lockedCount: "Mais 9 ferramentas esperam mar adentro.",
  },
  devs: {
    heading: "Feito para programadores",
    body: "Você já sabe uma linguagem, então Lanternfall pula o \"o que é uma variável\" e dedica o tempo ao que é realmente novo em Rust. As lições comparam Rust com o que você já conhece.",
    compare: "Comparar com",
    caption: {
      python: "Em Python, `a` e `b` apontam para a mesma lista. Rust não faz nenhuma das duas coisas: exatamente uma variável é dona do valor.",
      javascript: "Em JavaScript, `a` e `b` apontam para o mesmo array. Rust não faz nenhuma das duas coisas: exatamente uma variável é dona do valor.",
      cpp: "Em C++, isso copia a string sem avisar. Rust não faz nenhuma das duas coisas: exatamente uma variável é dona do valor.",
    },
    comments: {
      share: "os dois nomes compartilham uma lista",
      shareArray: "os dois nomes compartilham um array",
      copy: "uma cópia silenciosa",
      fine: "tudo bem",
      moves: "a posse passa para b",
      error: "error[E0382]",
    },
    facts: [
      { value: "50", label: "desafios de programação" },
      { value: "11", label: "ilhas para reacender" },
      { value: "15–25 h", label: "para terminar, mais ou menos" },
      { value: "3", label: "idiomas: English, Español, Português" },
    ],
  },
  gallery: {
    heading: "Mais de perto",
    shots: {
      explore_wreck_shore: "A Costa do Naufrágio, onde tudo começa. Ferrous tem algo para te contar.",
      coding_error: "A tela de código: a lição à esquerda, seu código à direita, e embaixo o compilador e Ferrous.",
      dialogue: "Cada ilha tem gente com problemas que, em segredo, são desafios de programação.",
      unlock: "Resolva desafios e Ferrous instala ferramentas novas no seu editor.",
      explore_tidewater: "Preamar, a segunda ilha.",
      title: "A tela de título. O Farol ainda está apagado.",
    },
    close: "Fechar",
    prev: "Captura anterior",
    next: "Próxima captura",
  },
  download: {
    heading: "Acenda sua primeira baliza",
    body: "Lanternfall é grátis. Instale o Rust, instale o jogo, e Ferrous vai te esperar na praia.",
    steps: [
      {
        title: "Instale o Rust",
        body: "Lanternfall compila seu código com o compilador real do Rust (1.85 ou mais recente), então você precisa dele antes. Baixe em [rustup.rs](https://rustup.rs): as opções padrão servem. No Windows, deixe ele instalar as Visual Studio C++ Build Tools quando pedir.",
      },
      { title: "Instale o Lanternfall", body: "Baixe o instalador do seu sistema e execute." },
      { title: "Jogue", body: "A tela de título verifica sua instalação do Rust e te orienta se faltar algo." },
    ],
    loading: "Procurando a versão mais recente…",
    cta: "Baixar para {os}",
    version: "Versão {version}",
    other: "Outros sistemas e versões portáteis",
    allReleases: "Todas as versões no GitHub",
    notYet: "A primeira versão está quase pronta. Acompanhe o projeto no GitHub para saber quando sair.",
    notYetCta: "Acompanhar no GitHub",
    unavailable: "Não foi possível falar com o GitHub agora. Os downloads estão na página de versões.",
    kinds: {
      "windows-setup": "Instalador para Windows",
      "windows-zip": "Windows, portátil (.zip)",
      "macos-dmg": "Imagem de disco para macOS (Apple Silicon e Intel)",
      "macos-zip": "App para macOS (.zip)",
      "linux-appimage": "AppImage para Linux",
      "linux-tar": "Linux, portátil (.tar.gz)",
    },
    mobile: "Lanternfall roda em Windows, macOS e Linux. Mande esta página para o seu computador:",
    share: "Compartilhar link",
    copy: "Copiar link",
    copied: "Link copiado",
    warnings: {
      summary: "Apareceu \"editor desconhecido\" ou \"não pode ser aberto\"?",
      body: "Lanternfall ainda não é assinado com um certificado pago, então seu sistema pode avisar na primeira vez.",
      windows: "**Windows:** clique em *Mais informações* e depois em *Executar assim mesmo*.",
      macos: "**macOS:** abra uma vez e feche o aviso; depois vá em *Ajustes do Sistema → Privacidade e Segurança* e clique em *Abrir Mesmo Assim*.",
      linux: "**Linux:** torne o AppImage executável (`chmod +x`) e execute.",
    },
    requirements: {
      title: "Requisitos",
      items: [
        "Windows 10/11 (64 bits), macOS 11 ou mais recente (Apple Silicon ou Intel), ou Linux de 64 bits com X11 ou XWayland",
        "Rust 1.85 ou mais recente, instalado com o rustup",
        "Gráficos OpenGL 2.1, tela de 1280×720, teclado e mouse",
      ],
    },
  },
  faq: {
    heading: "Perguntas",
    items: [
      {
        q: "É grátis mesmo?",
        a: "Sim. Sem anúncios, sem conta e sem nada para comprar. O código do jogo é aberto (MIT ou Apache-2.0); a arte, a música e a história são © Panda Studios.",
      },
      {
        q: "Preciso saber programar?",
        a: "Um pouco. Lanternfall é para quem já sabe escrever programas simples em outra linguagem: Python, JavaScript, C#, Java, C++, Go… Você não precisa saber nada de Rust. É para isso que o jogo existe.",
      },
      {
        q: "Quanto tempo dura?",
        a: "Mais ou menos de 15 a 25 horas: 50 desafios em 11 ilhas. Depende de quanto Rust você já sabe.",
      },
      {
        q: "Precisa de internet?",
        a: "Não. Seu código é compilado e executado no seu próprio computador, e não há telemetria. A única requisição de rede é uma verificação opcional de versões novas quando o jogo abre; dá para desligar nos Ajustes.",
      },
      {
        q: "Como funcionam as atualizações?",
        a: "Quando sai uma versão nova, a tela de título avisa. Baixe e instale por cima da antiga: seus jogos salvos são mantidos.",
      },
      {
        q: "Em quais idiomas está?",
        a: "Inglês, espanhol (Espanha) e português do Brasil: história, lições, desafios e interface. Troque quando quiser. Os identificadores do código continuam em inglês, como no Rust do mundo real.",
      },
      {
        q: "Dá para jogar no celular ou tablet?",
        a: "Não. Você vai escrever código de verdade para um compilador de verdade, então Lanternfall precisa de Windows, macOS ou Linux.",
      },
    ],
  },
  footer: {
    madeBy: "Lanternfall é um jogo da Panda Studios.",
    source: "Código-fonte",
    changelog: "Novidades",
    bugs: "Relatar um bug",
    licence: "Código: MIT ou Apache-2.0. Arte, música e história © 2026 Panda Studios.",
  },
  ferrous: {
    label: "Ferrous, o caranguejo mecânico",
    lines: {
      top: "Oh! Uma visita. Cuidado com os destroços.",
      story: "Enferrujadas. As duas garras. Nem pergunte.",
      forge: "O compilador resmunga, eu traduzo, você conserta. Trabalho em equipe!",
      learn: "Vamos rápido pelas partes fáceis. Prometo.",
      editor: "Vivo mexendo na sua bancada. Você vai ver.",
      devs: "Já sabe Python? Ótimo. Rust ainda vai te surpreender.",
      gallery: "Esse sou eu! Do meu lado bom.",
      download: "Quando quiser, Vigia.",
    },
    click: ["*cliques felizes*", "Cuidado, sou maquinaria delicada.", "Clique-claque!", "Isso faz cócegas nas engrenagens."],
  },
};
