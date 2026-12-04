# Glossário — Português (Brasil)

Use these exactly, everywhere (dialogue, lessons, tasks, comments, strings, UI). `você` to
the player, `vocês` for groups. Gender (M/F) is given where Portuguese needs it; keep it
consistent. If an English pronoun contradicts the gender below, follow the English and mention it.

## Characters (NPC `name` and dialogue references)

| English | Português | |
|---|---|---|
| Ferrous | Ferrous | M, clockwork crab |
| You (the player) | Você | speaker name |
| Keeper (the player's role / title) | Vigia | invariant: "o/a Vigia"; avoid gendered articles for the player |
| Old Marrow | Velho Marrow | M |
| Marrow's Boat | Barco do Marrow | |
| Sign | Placa | |
| Gearbox | Engrenagem | M (automaton; treat as a name) |
| Harbormaster Nell | Chefe do porto Nell | F |
| Old Pike | Velho Pike | M |
| Captain Brine | Capitão Brine | M |
| Kit | Kit | M (kid) |
| Bailiff Rook | Meirinho Rook | M |
| Clerk Quill | Escrivão Quill | M |
| Cartographer Vela | Cartógrafa Vela | F |
| The Borrow Warden | O Guardião dos Empréstimos | M |
| Guildmaster Orla | Mestra Orla | F |
| Apprentice Tam / Wick / Ember / Flint / Ivy | Aprendiz Tam / Wick / Ember / Flint / Ivy | Tam M, Wick M, Ember F, Flint M, Ivy F |
| Surveyor Juno | Agrimensora Juno | F |
| Salvager Rusk | Sucateiro Rusk | M |
| Tallykeeper Pell | Contador Pell | M |
| The Crane | O Guindaste | |
| Nib | Nib | |
| Archivist Moth | Arquivista Moth | F |
| Page Lio | Pajem Lio | M |
| Lectern | Atril | |
| Smith Brann | Ferreiro Brann | M |
| Inspector Gauge | Inspetora Gauge | F |
| Stoker Dorrit | Foguista Dorrit | M |
| Assembly Line | Linha de Montagem | |
| Stamping Press | Prensa de Estampar | |
| Cog Cutter | Cortadora de Engrenagens | |
| Spring Winder | Enroladora de Molas | |
| Lens Grinder | Polidora de Lentes | |
| Bolt Header | Forjadora de Parafusos | |
| Washer Punch | Puncionadora de Arruelas | |
| Conveyor Belt | Esteira Transportadora | |
| Worker Nine / Worker Four | Operária Nove / Operária Quatro | F (bees) |
| Queen Cogsworth | Rainha Cogsworth | F |
| Beekeeper Hazel | Apicultora Hazel | F |
| The Comb Loom | O Tear de Favos | |
| The Static | A Estática | F |
| Operator Wren | Operadora Wren | F |
| Keeper Odo's Log | Diário do Vigia Odo | Odo M |
| Courier Pip | Mensageiro Pip | M |
| Keeper Ilse | Vigia Ilse | F |
| The Stubborn Gull / The Patient Herring / The Rusty Anchor (ships) | A Gaivota Teimosa / O Arenque Paciente / A Âncora Enferrujada | |

## Places

| English | Português |
|---|---|
| Wreck Shore | Costa do Naufrágio |
| Tidewater | Preamar |
| Warden's Isle | Ilha do Guardião |
| Cartographers' Guild | Guilda dos Cartógrafos |
| The Wreckyard | O Ferro-Velho |
| The Archive | O Arquivo |
| Clockwork Foundry | Fundição Mecânica |
| Signal Tower | Torre de Sinais |
| The Hive | A Colmeia |
| The Lighthouse | O Farol |
| Dawn Harbor | Porto da Aurora |
| the archipelago | o arquipélago |

(In Lantern Protocol data, island values stay English: `island=Tidewater`.)

## Story and game terms

| English | Português |
|---|---|
| beacon | baliza |
| lighthouse | farol |
| Lantern Network | Rede de Lanternas |
| Lantern Protocol | Protocolo Lanterna |
| the (Rust) forge | a forja (do Rust) |
| codex | códice |
| workbench / bench | bancada |
| hint | dica |
| Run (button) | Executar |
| challenge | desafio |
| lesson / task / examples | lição / tarefa / exemplos |
| hidden checks / tests | verificações ocultas / testes |
| editor upgrade | melhoria do editor |
| chapter | capítulo |
| clockwork | mecânico / de corda |

## Editor upgrades (`upgrades.toml` names; also mentioned in dialogue)

| English | Português |
|---|---|
| Bracket Pairs | Pares de Parênteses |
| Error Lens | Lupa de Erros |
| Word Completion | Autocompletar Palavras |
| Lantern Language Server | Servidor de Linguagem Lanterna |
| Hover Docs | Documentação Flutuante |
| Quick Fixes | Correções Rápidas |
| Navigator's Compass | Bússola do Navegador |
| Polishing Drum | Tambor de Polimento |
| Card Catalog | Fichário |
| Die Stamp | Cunho |
| Signal Tester | Testador de Sinais |
| Hive Whisper | Sussurro da Colmeia |
| Lighthouse Lens | Lente do Farol |

## Rust terminology

Keep Rust keywords, types and std names in code font as in English (`String`, `Vec`, `Option`,
`Result`, `match`, `impl`...). In prose:

| English | Português |
|---|---|
| ownership / owner | posse (ownership) / dono |
| borrow / borrowing / borrow checker | empréstimo / pegar emprestado / verificador de empréstimos (borrow checker) |
| move (a value) | mover |
| reference / mutable reference | referência / referência mutável |
| lifetime | tempo de vida (lifetime) |
| trait / struct / enum / closure / crate / macro / slice | trait / struct / enum / closure / crate / macro / slice (o trait, a struct, o enum, a closure, o crate, a macro, o slice) |
| generics | genéricos |
| pattern matching | casamento de padrões (pattern matching) |
| shadowing | sombreamento (shadowing) |
| string | string (ou `String` / `&str` no código) |
| method / associated function | método / função associada |
| iterator / adapter | iterador / adaptador |
| thread / channel / lock | thread / canal / trava (lock) |
| panic | pânico (`panic!`) |
| compile / compiler / compile error | compilar / compilador / erro de compilação |
| statement / expression | instrução (statement) / expressão |
| unit type | tipo unit |
| field / variant | campo / variante |
| immutable / mutable | imutável / mutável |
| server / client / connection | servidor / cliente / conexão |
