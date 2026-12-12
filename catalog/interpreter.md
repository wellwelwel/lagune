# Interpreter vulnerabilities

> - This knowledge extends your judgment. Apply what fits the project and keep reasoning beyond the list.
> - Source: OWASP, <https://cheatsheetseries.owasp.org/> and <https://owasp.org/www-community/attacks/>.

## Rules

- This specialization audits and explains.
- By default, it never rewrites your code.

## What to look for

This terrain is **a value the code hands to something that reads instructions out of it**: the language's own evaluator or native deserializer, a module loader, a function looked up by name, a shell, a NoSQL, LDAP, XPath, or filter query, a format or protocol of the project's own, a Server-Side Include, a log, or a response header, and code the application loads at runtime from an origin it never verified. A relational query is `sql`, a local file opened by path is `path`, a destination the server fetches or redirects to is `network`, an XML parser's entities are `xml`, markup the browser renders is `browser`, a spreadsheet formula is `csv`, how a package manager installs dependencies is `dependency`, and a credential written to a log is `secrets`.

### Deterministic pre-pass

Run the interpreter hook first: call `lagune_read` with `command` set to `interpreter` to scan the whole project, or add `arguments` set to `["--dir", "<DIR>"]` for a directory or `["--file", "<FILE>"]` for a single file. It reads each file as text by its extension's rules, for javascript, python, php, ruby, java, kotlin, go, rust, c, cpp, and csharp. **Dynamic-execution sinks to review** lists each file with the kinds of sink it holds, never the line, so find every call yourself. No entry is a finding by itself, and the hook always exits 0. It flags nothing in any other file, such as a shell script, an `.shtml` page, an `.ejs`, `.erb`, or **Jinja** template, or a server config. Read the flagged code, never run it, nor any remote or runtime-fetched code it pulls in.

To score one snippet, set `arguments` to `["--lang", "<LANGUAGE>", "--pattern", "<SNIPPET>"]`. It prints `careful` when the snippet holds a sink, as `eval(x)` in javascript does, and `safe` otherwise, as for `json.loads(x)` in python.

### Code evaluation and native deserialization

A string reaches the language's own evaluator: `eval`, `exec`, `Function(...)`, `setTimeout` or `setInterval` with a string body, `vm`, a template engine compiling a template the user wrote (`render_template_string`, a **Jinja** `Template`, `Handlebars.compile`, `ejs.render`), or an expression language such as SpEL, OGNL, or MVEL. Concatenation is the tell: `1; <command>` appended into `eval("x = " + arg)` runs the trailing statement. A native deserializer handed untrusted bytes (`pickle`, `Marshal.load`, `ObjectInputStream`, `BinaryFormatter`) runs code the same way, through gadget chains its language's specialization names. The hook misses template compilation and expression languages.

Safer shapes, where they fit:

- **Remove the evaluator:** a `Map` or own-key lookup from a validated key to a real function, plain branching, or a data-only parser (`JSON.parse`, `json.loads`, `ast.literal_eval`, `yaml.safe_load`).
- **Render a fixed template** and pass the user's value to it as data.
- **Where running dynamic code is the feature**, run it behind an allowlist in a separate process or isolate with no filesystem, process, or network reach.

Does not close it: **Node.js**'s `vm` or `vm2`, Python's `eval` with emptied `__builtins__`, a keyword blocklist in front of the evaluator, or a lookup on a plain object, where `constructor` and `__proto__` resolve.

### Dynamic include and import

A path or module name built from a request value reaches `include`, `require`, `import()`, `__import__`, `importlib.import_module`, or a template or view path, as `include($_GET['page'] . '.php')` does. It loads a remote URL, an uploaded file, a sibling through `../`, or a secret on disk, and runs it as code or discloses it. The hook misses `importlib.import_module` and a view path.

Safer shape: a `Map` or own-key lookup from a validated key to a fixed path in code (`{ contact: './pages/contact' }`), rejecting anything else, in a directory that holds nothing executable the feature should not expose. Where a path must be derived, canonicalize it and confirm it starts with the base directory followed by a separator.

Does not close it: appending a fixed extension, which a null byte, an extra extension, or an encoded separator defeats, stripping `../`, or a prefix check without the trailing separator, which `/base-evil` passes.

### Function or method chosen by name

The request names what runs: `$action()`, `call_user_func($_GET['fn'])`, `obj[req.method]()`, `getattr(module, name)()`, Ruby's `send` or `constantize`, or reflection such as `Class.forName` with `Method.invoke`. With the caller's arguments it runs `system`, a file writer, or a deserializer, and without them it still reaches every function in scope. Of these, the hook flags only PHP's `call_user_func`.

Safer shape: a `Map` or own-key lookup from a validated key to a handler defined in code.

Does not close it: checking that the name exists or is callable (`typeof`, `in`, `method_exists`, `function_exists`, `respond_to?`, `hasattr`), which built-in and inherited names pass, or a blocklist of dangerous names.

### OS command

A shell runs a string built with input, through `exec`, `system`, `popen`, `shell=True` or `shell: true`, backticks, or a single-string `Runtime.exec`: `; <command>` appends a command, and `#` comments out the rest, dropping a trailing `-type f`. An argument array still runs the attacker's choice when a value beginning with `-` is read as an option (`--upload-pack=` to `git`), when a `.bat` or `.cmd` target is parsed again by `cmd.exe` on **Windows**, or when the program's path comes from the environment, such as `$APPHOME`, or from a `$PATH` the attacker can set. The hook flags **Node.js**'s `spawn` and `execFile` only through the `child_process` import line or `shell: true`, and never `subprocess.run` or `Popen` without `shell=True`.

Safer shapes, where they fit:

- **No subprocess:** a library call, such as a mail API instead of a `mail` process.
- **An argument array** (`execve`, `ProcessBuilder`, `execFile`, a `subprocess` list), with `--` before the user's values or a leading `-` rejected.
- **A fixed program:** an absolute path, never one read from the environment, and the child's `PATH` pinned wherever the attacker can reach the environment.

Does not close it: a metacharacter blocklist, `escapeshellcmd`, which still lets the value add arguments, or an argument array that leaves a value free to begin with `-` or reads its program path from the environment.

### NoSQL operator injection

The value arrives as an object, not a string: `{ "user": { "$ne": null } }` in a JSON body or `user[$ne]=` in a query string turns an equality into an operator, and `$where`, `$function`, or `db.eval` runs server-side JavaScript. The hook reads no query.

Safer shape: the driver's typed query API, with each value checked against the type its field expects or every user key beginning with `$` rejected at any depth, and server-side JavaScript turned off.

Does not close it: escaping the value as a string, or rejecting `$` keys only at the top level of the body.

### LDAP, XPath, and filter query injection

A query string assembled from input: LDAP's `*` widens a search and `)(` adds a clause, an XPath quote closes the literal before an always-true clause such as `' or '1'='1`, and an RSQL or FIQL expression behind a REST `?filter=` parameter reaches fields and operators the endpoint never meant to expose. LDAP has two contexts, a search filter and a distinguished name, each with its own characters and rules. The hook reads none of these.

Safer shapes, where they fit:

- **LDAP:** a filter built with placeholders or a filter builder, or else each value escaped by the encoder for the context it lands in.
- **XPath:** a precompiled query with a variable resolver, never a path assembled from request strings.
- **RSQL or FIQL:** the expression parsed by its library and mapped onto an allowlist of fields and operators.

Does not close it: the distinguished-name encoder on a filter value or the filter encoder on a distinguished name, or escaping quotes into an XPath string, since XPath 1.0 literals have no escape.

### A format or protocol of the project's own

A homegrown command syntax, a record format joined by a delimiter, a control-character protocol, a template dialect, or a network protocol stream interprets its reserved characters, the OWASP Custom Special Character Injection case. A delimiter splits one field into two (`|admin|` appended to a profile escalates it), and a comment marker such as `<!--` truncates the rest of the parse.

Safer shape: a strict serializer and parser for the format that encode every reserved character, never hand-joined strings, with each value validated against an allowlist.

### Server-Side Includes

A user value reaches a page the server parses for SSI, such as an `.shtml` page or any page under **Apache**'s `Includes` or **nginx**'s `ssi on`: `<!--#exec cmd="..."-->` runs a command, and `<!--#include-->`, `<!--#echo var="..."-->`, and `<!--#config-->` read files, leak server variables, or reshape output. The hook reads neither the pages nor the server's configuration.

Safer shape: SSI turned off where the feature does not need it, or else untrusted values kept out of every parsed page, or written there with `< ! # = / . " - >` encoded.

Does not close it: `IncludesNOEXEC`, which leaves `#include` and `#echo` working, or stripping only `#exec`.

### Log injection and a forged actor

A value written raw into a log splits it: a newline forges a second entry with a real level and a false actor, a delimiter breaks a structured line, an ANSI escape rewrites the terminal that tails it, and markup or code runs where the log is served or evaluated. An actor taken from a header, cookie, or parameter the caller sets lets them write `user=admin` into the record of their own action, so the trail can be repudiated. The hook reads no log call.

Safer shape: a structured logger that encodes each untrusted value as one bound field, or else every control character and Unicode line separator neutralized on write, with the actor taken from the authenticated server-side session.

Does not close it: removing `\n` alone, which `\r`, U+0085, U+2028, and U+2029 pass.

### Response header injection

A request value reaches a response header, such as `Location`, `Set-Cookie`, or any header built from a parameter, and its `%0d%0a` decodes to CR LF: one pair adds a header, and a doubled pair ends the headers and starts a second response the attacker writes (response splitting), which a shared proxy connection serves to another user (cross-user defacement) and a shared cache to every later visitor (cache poisoning). Most current frameworks' header setters reject CR and LF, so the open form is usually a header written raw, by a CGI script printing it or a response assembled on a socket. The hook reads no header.

Safer shape: a header setter that rejects or encodes CR, LF, and every character outside visible ASCII, or that same check on the value before a raw write.

Does not close it: removing only the `\r\n` pair or only the first match, a check made before the value is decoded, or a proxy in front that refuses CR and LF.

### Validation and filters in front of an interpreter

A filter that reads the raw text loses to the interpreter's own flexibility: comment insertion, function synonyms, whitespace and case tricks, and any encoding the filter does not undo, such as `%2531` (an encoded `%` that decodes to `%31`, then `1`), double percent-encoding, overlong UTF-8, hex or HTML entities, or a look-alike Unicode codepoint. Validation alone also fails a field that legitimately needs special characters.

Safer shape: the safe interface the vector's own block names, backed by allowlist validation (an allowed set or a tight pattern such as `^[a-z0-9]{3,10}$`, with a length bound) on the canonical form: decoded through every layer and normalized once, with anything that still decodes rejected.

Does not close it: a WAF, a blocklist, or any filter as the only thing between the value and the interpreter.

### Code loaded from an unverified origin

The application runs code from where it never verified it, with no user input involved (CWE-494): `new URLClassLoader(url)` then `Class.forName(name, true, loader)`, `Assembly.Load` from a path, `plugin.Open`, a `.so`, `.dll`, plugin, or script read from a world-writable or attacker-reachable directory or a downloaded file, or a runtime update or module fetched over the network, as an applet over plain HTTP once was. A constant path into a writable directory, or a constant URL, verifies nothing. The Java-specific forms of mutable mobile code, a non-final public field or a constructor-bypassing object hijack, are `java`. The hook flags `plugin.Open` and `Assembly.Load`, never `URLClassLoader`, `dlopen`, or `ctypes`.

Safer shape: code loaded only from a fixed location in code, never one assembled from input, that no lower-privileged actor can write, or else its bytes verified before they run, by a signature against a pinned public key or a hash against a known-good value, fetched over TLS.

Does not close it: TLS alone, a hash fetched from the same place as the code, or verifying a file and then loading it again by path, which lets it be swapped in between.

## How to act on the result

- **In detect (detection):** a sink is a finding once a value an attacker can influence reaches it, never for a string fully defined in code, while code loaded from an unverified origin is a finding on the origin, with no value to trace. Where a block's safer shape lives outside the repository, such as a deployed web server's SSI setting or a database's server-side JavaScript, record a side quest under Not determined asking whether it holds, named by what it guards.
- **In verify (proof):** the control holds once the code carries its block's safer shape and none of its decoys. A deployed setting never keeps a finding open: point the summary at detect's side quest for it.
