# Hook agent: rileva i loop di agenti senza limiti

> Questa pagina non è aggiornata rispetto alla versione inglese. [Leggi la versione originale](https://lagune.ai/docs/hooks/agent).

> Analizza una codebase alla ricerca di chiamate ad agenti e LLM senza limite di passi o di tempo, oppure valuta una singola chiamata, dalla riga di comando.

Canonico: https://lagune.ai/it-IT/docs/hooks/agent
Lingua: it-IT
Originale: https://lagune.ai/docs/hooks/agent
Ultimo aggiornamento: 2026-11-04

L'hook `agent` segnala i **runtime di agenti che girano in loop senza limite di turni, di budget o di tempo**, la falla di autonomia fuori controllo che trasforma un input costruito ad arte in costi illimitati o in un'escalation di prompt injection. È **consapevole del linguaggio** e copre i due ecosistemi di framework per agenti: **JavaScript** (il runtime `query` dell'SDK per agenti di **Claude**) e **Python** (**LangChain**, **LangGraph**, **CrewAI**, **OpenAI Agents**). È il motore deterministico dietro la [specializzazione `llm`](https://lagune.ai/it-IT/docs/catalog), e puoi eseguirlo tu stesso in modalità **scan** o **check**.

## Come eseguirlo

**Analizza la codebase**

```bash
npx lagune read agent                # scans the whole project
npx lagune read agent --dir src/ai   # scans a directory
npx lagune read agent --file chat.ts # scans a single file
```

**Controlla una chiamata**

```bash
npx lagune read agent --lang javascript --pattern 'query({ prompt })'                           # => uncapped
npx lagune read agent --lang javascript --pattern 'query({ prompt, options: { maxTurns: 5 } })' # => safe
npx lagune read agent --lang python --pattern 'AgentExecutor(agent=a, max_iterations=None)'     # => uncapped
```

Ogni riga sotto **Uncapped agent loops found** è, in un file che importa un SDK per agenti, o il runtime `query` dell'SDK per agenti di Claude chiamato senza limite di turni, di budget o di tempo (JavaScript, illimitato per impostazione predefinita), o la rimozione esplicita del limite predefinito di un framework, come `max_iterations=None` / `max_turns=None` (Python, limitato per impostazione predefinita). In entrambi i casi esce con un codice diverso da zero. `generateText`/`streamText` dell'SDK AI di Vercel eseguono per impostazione predefinita un solo passo (`stopWhen: stepCountIs(1)`), quindi una chiamata semplice non può andare in loop e non viene segnalata, e un normale `db.query(...)` non viene mai scambiato per una chiamata a un agente. Un'esecuzione pulita stampa `no uncapped agent loops found`.

## Come leggere il verdetto

| Verdetto   | Significato                                                                                                                                     |
| ---------- | ----------------------------------------------------------------------------------------------------------------------------------------------- |
| `uncapped` | Una chiamata al runtime `query` senza limite (JS), o una rimozione esplicita del limite (`=None`, Py).                                          |
| `safe`     | Una chiamata `query` che imposta un limite, una generazione a passo singolo o la chiamata a un framework limitato per impostazione predefinita. |
| `invalid`  | Il frammento non contiene alcuna chiamata ad agenti riconoscibile da giudicare.                                                                 |

### Opzioni della CLI

| Opzione     | Valore                 | Descrizione                                                                      |
| ----------- | ---------------------- | -------------------------------------------------------------------------------- |
| `--pattern` | un frammento di codice | Controlla una chiamata. Ripetila per controllarne diverse, un verdetto per riga. |
| `--lang`    | un linguaggio          | Obbligatoria con `--pattern`: `javascript` o `python`.                           |
| `--dir`     | una directory          | Limita l'analisi a una directory. Si ripete e si combina con `--file`.           |
| `--file`    | un file                | Limita l'analisi a un singolo file. Si ripete e si combina con `--dir`.          |

Senza opzioni analizza l'intero progetto. `--pattern` richiede `--lang` e non si può combinare con `--dir` o `--file`.

### Scegli cosa analizza

Lascia fuori ciò che **Git** ignora. Per lasciare fuori altro, o per analizzare ciò che **Git** ignora, assegna impostazioni proprie a `agent`:

```bash
npx lagune write add --ignore test/fixtures --checker agent
```

```json
{
  "checkers": {
    "agent": { "gitignore": false, "ignore": ["test/fixtures"] }
  }
}
```

Tutte le impostazioni sono in [Configura gli hook](https://lagune.ai/it-IT/docs/hooks/configure).

**Al meglio delle possibilità, non esaustivo**

Un loop di agente scritto a mano, in qualsiasi linguaggio, va oltre un'analisi statica. Consideralo una base solida, non un inventario completo.

**Suggerimento**

L'hook decide solo il limite: la delimitazione delle capacità, la commistione di livelli di fiducia e l'autorizzazione restano valutazioni coperte dalla [specializzazione `llm`](https://lagune.ai/it-IT/docs/catalog).

## Domande frequenti

### Perché limitare il loop di un agente?

Un agente senza limiti può essere spinto in una ricorsione, in costi o in un'escalation di prompt injection senza fine. Impostare maxTurns/maxBudgetUsd/stopWhen/signal lo delimita, e l'hook agent segnala una chiamata al runtime query che non ne imposta nessuno.
